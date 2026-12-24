//! Length-limited decoder for the authored Sculta portrait assembly.
use crate::{Error, JOINTS, Point, Result, digest};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit as inflate;
use std::sync::OnceLock;

const PACK: &[u8] = include_bytes!("../../../../assets/portrait.fpsolid");
pub const PORTRAIT_SHA256: &str =
    "c49a7ea3e8d49cb441ef909208571f73259b6e6d625d4b465f95f92aec690543";

/// Consecutive vertices and triangles assigned to a named draw. A triangle
/// can also reference earlier vertices in this solid, e.g. at the ear root.
#[derive(serde::Deserialize)]
pub(super) struct Section {
    pub name: String,
    pub vertices: usize,
    pub triangles: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Landmark {
    /// Relative to the lip seam on skin, or to the upper lid on a globe.
    pub height_mm: f64,
    /// Fractional recess on the original nasal or oral sheet.
    pub recess: f64,
}

pub(super) struct Part {
    pub sections: Vec<Section>,
    pub rest_mm: Vec<Point>,
    pub landmarks: Vec<Landmark>,
    pub joints: Vec<u8>,
    pub weights: Vec<[f64; 4]>,
    pub faces: Vec<[u32; 3]>,
    /// One attachment on the face per station of a wet boundary.
    pub rim: Vec<super::express::LidRoot>,
}

fn error() -> Error {
    Error::new(
        "portrait_data",
        "The facial assembly has an unexpected digest or structure",
        "Rebuild the Sculta portrait and verify its receipt.",
    )
}

struct Bytes<'a>(&'a [u8]);
impl<'a> Bytes<'a> {
    fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let (chunk, rest) = self.0.split_at_checked(n).ok_or_else(error)?;
        self.0 = rest;
        Ok(chunk)
    }
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.bytes(N)?.try_into().map_err(|_| error())
    }
    fn int(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take()?))
    }
    fn coord(&mut self) -> Result<f64> {
        Ok(f64::from(i32::from_le_bytes(self.take()?)) * 0.001)
    }
    fn weight(&mut self) -> Result<f64> {
        Ok(f64::from(u16::from_le_bytes(self.take()?)) / 65535.)
    }
}

fn decode(data: &[u8]) -> Result<Vec<Part>> {
    if data.len() != PACK.len() || digest(data) != PORTRAIT_SHA256 {
        return Err(error());
    }
    let mut source = Bytes(data);
    if source.bytes(8)? != b"SCLFACE2" {
        return Err(error());
    }
    let header = source.int()? as usize;
    let size = source.int()? as usize;
    if header > 8192 || size > 24 * 1024 * 1024 {
        return Err(error());
    }
    let index: Vec<Vec<Section>> =
        serde_json::from_slice(source.bytes(header)?).map_err(|_| error())?;
    let expected: &[&[&str]] = &[
        &["corner_L"],
        &["corner_R"],
        &["face", "pinna_L", "pinna_R"],
        &["film_L"],
        &["film_R"],
        &["globe_L"],
        &["globe_R"],
        &["lower_1_L"],
        &["lower_1_R"],
        &["lower_2_L"],
        &["lower_2_R"],
        &["lower_3_L"],
        &["lower_3_R"],
        &["lower_4_L"],
        &["lower_4_R"],
        &["tear_L"],
        &["tear_R"],
        &["upper_1_L"],
        &["upper_1_R"],
        &["upper_2_L"],
        &["upper_2_R"],
        &["upper_3_L"],
        &["upper_3_R"],
        &["upper_4_L"],
        &["upper_4_R"],
    ];
    if index.len() != expected.len() {
        return Err(error());
    }
    let bytes = inflate(source.0, size).map_err(|_| error())?;
    if bytes.len() != size {
        return Err(error());
    }
    let mut rd = Bytes(&bytes);
    let mut out = Vec::with_capacity(index.len());
    for (sections, names) in index.into_iter().zip(expected) {
        if sections
            .iter()
            .map(|s| s.name.as_str())
            .ne(names.iter().copied())
            || sections.iter().any(|s| {
                !(4..=400_000).contains(&s.vertices) || !(4..=800_000).contains(&s.triangles)
            })
        {
            return Err(error());
        }
        let n = sections.iter().map(|s| s.vertices).sum::<usize>();
        let m = sections.iter().map(|s| s.triangles).sum::<usize>();
        if !(4..=400_000).contains(&n) || m != 2 * n - 4 || 27 * n + 12 * m > rd.0.len() {
            return Err(error());
        }
        let mut rest_mm = Vec::with_capacity(n);
        let mut landmarks = Vec::with_capacity(n);
        let mut joints = Vec::with_capacity(4 * n);
        let mut weights = Vec::with_capacity(n);
        for _ in 0..n {
            let p = [rd.coord()?, rd.coord()?, rd.coord()?];
            let links = rd.take::<4>()?;
            let w = [rd.weight()?, rd.weight()?, rd.weight()?, rd.weight()?];
            let height_mm = f64::from(i16::from_le_bytes(rd.take()?)) * 0.001;
            let recess = f64::from(rd.take::<1>()?[0]) / 255.;
            let nose = (1631.0..1665.).contains(&p[2]) && p[0].abs() <= 23. && p[1] <= -76.;
            // The lip margins turn back around both anterior arches.
            let mouth = (1603.0..1632.).contains(&p[2]) && p[0].abs() <= 27. && p[1] <= -55.;
            if p[0].abs() > 230.
                || p[1].abs() > 200.
                || !(1400.0..1900.).contains(&p[2])
                || height_mm.abs() > 20.
                || (recess > 0. && (names[0] != "face" || !(nose || mouth)))
                || links.iter().any(|&i| i as usize >= JOINTS)
                || links
                    .iter()
                    .zip(w)
                    .any(|(&i, weight)| weight == 0. && i != 0)
                || (w.iter().sum::<f64>() - 1.).abs() > 1e-8
            {
                return Err(error());
            }
            rest_mm.push(p);
            landmarks.push(Landmark { height_mm, recess });
            joints.extend(links);
            weights.push(w);
        }
        let mut faces = Vec::with_capacity(m);
        let mut limit = 0;
        for section in &sections {
            let base = limit;
            limit += section.vertices;
            for _ in 0..section.triangles {
                let tri = [rd.int()?, rd.int()?, rd.int()?];
                if tri.iter().any(|&i| i as usize >= limit)
                    || tri.iter().all(|&i| (i as usize) < base)
                    || tri[0] == tri[1]
                    || tri[1] == tri[2]
                    || tri[0] == tri[2]
                {
                    return Err(error());
                }
                faces.push(tri);
            }
        }
        // The checked assembly orders the facial shell before both
        // pairs of wet boundaries. All four share its triangle indices.
        let rim = match names[0] {
            "film_L" | "film_R" | "tear_L" | "tear_R" => {
                let skin = out.get(2).ok_or_else(error)?;
                super::wet::bind(skin, &rest_mm).ok_or_else(error)?
            }
            _ => Vec::new(),
        };
        out.push(Part {
            rim,
            sections,
            rest_mm,
            landmarks,
            joints,
            weights,
            faces,
        });
    }
    if !rd.0.is_empty() {
        return Err(error());
    }
    Ok(out)
}

pub(super) fn parts() -> Result<&'static [Part]> {
    static MODEL: OnceLock<Result<Vec<Part>>> = OnceLock::new();
    MODEL
        .get_or_init(|| decode(PACK))
        .as_deref()
        .map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whole_file_and_joint_bindings() {
        let parts = parts().unwrap();
        assert_eq!(parts.len(), 25);
        assert_eq!(parts.iter().map(|p| p.sections.len()).sum::<usize>(), 27);
        for (arch, joint) in [("upper", 103), ("lower", 104)] {
            let crowns: Vec<_> = parts
                .iter()
                .filter(|p| p.sections[0].name.starts_with(arch))
                .collect();
            assert_eq!(crowns.len(), 8);
            for part in crowns {
                let (joints, tail) = part.joints.as_chunks::<4>();
                assert!(tail.is_empty());
                assert_eq!(joints.len(), part.rest_mm.len());
                assert!(joints.iter().all(|&links| links == [joint, 0, 0, 0]));
                assert!(part.weights.iter().all(|w| *w == [1., 0., 0., 0.]));
            }
        }
        let mut bytes = PACK.to_vec();
        assert!(decode(&bytes[1..]).is_err());
        let n = bytes.len();
        bytes[n - 1] ^= 1;
        assert!(decode(&bytes).is_err());
        assert!(decode(&[]).is_err());
    }

    #[test]
    fn both_pinnae_share_the_closed_head_surface() {
        use std::collections::BTreeSet;
        let face = &parts().unwrap()[2];
        let mut edges = BTreeSet::new();
        let mut used = BTreeSet::new();
        let skull = face.sections[0].vertices as u32;
        let mut first = 0;
        for (index, section) in face.sections.iter().enumerate() {
            let mut port = BTreeSet::new();
            let end = first + section.triangles;
            for &[a, b, c] in &face.faces[first..end] {
                for (i, j) in [(a, b), (b, c), (c, a)] {
                    assert!(edges.insert((i, j)));
                    used.insert(i);
                    if index != 0 && i < skull {
                        assert_eq!(face.rest_mm[i as usize][0] > 0., index == 1);
                        port.insert(i);
                    }
                }
            }
            if index != 0 {
                assert!(port.len() >= 3);
            }
            first = end;
        }
        assert_eq!(used.len(), face.rest_mm.len());
        assert!(edges.iter().all(|&(i, j)| edges.contains(&(j, i))));
        assert_eq!(face.faces.len(), 2 * used.len() - 4);
    }
}
