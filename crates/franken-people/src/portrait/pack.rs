//! Length-limited decoder for the authored Sculta portrait assembly.
use crate::{Error, JOINTS, Point, Result, digest};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit as inflate;
use std::sync::OnceLock;

const PACK: &[u8] = include_bytes!("../../../../assets/portrait.fpsolid");
pub const PORTRAIT_SHA256: &str =
    "9595742ed2789aba4a1e5dcf9b117321d0569e1ee703f20021d79fb075912b1e";

pub(super) struct Part {
    pub name: String,
    pub rest_mm: Vec<Point>,
    pub joints: Vec<u8>,
    pub weights: Vec<[f64; 4]>,
    pub faces: Vec<[u32; 3]>,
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
    if source.bytes(8)? != b"SCLFACE1" {
        return Err(error());
    }
    let header = source.int()? as usize;
    let size = source.int()? as usize;
    if header > 8192 || size > 24 * 1024 * 1024 {
        return Err(error());
    }
    let index: Vec<(String, usize, usize)> =
        serde_json::from_slice(source.bytes(header)?).map_err(|_| error())?;
    if index.is_empty() || index.len() > 256 {
        return Err(error());
    }
    let bytes = inflate(source.0, size).map_err(|_| error())?;
    if bytes.len() != size {
        return Err(error());
    }
    let mut rd = Bytes(&bytes);
    let mut out = Vec::with_capacity(index.len());
    for (name, n, m) in index {
        if !(4..=400_000).contains(&n) || m != 2 * n - 4 || 24 * n + 12 * m > rd.0.len() {
            return Err(error());
        }
        let mut rest_mm = Vec::with_capacity(n);
        let mut joints = Vec::with_capacity(4 * n);
        let mut weights = Vec::with_capacity(n);
        for _ in 0..n {
            let p = [rd.coord()?, rd.coord()?, rd.coord()?];
            let links = rd.take::<4>()?;
            let w = [rd.weight()?, rd.weight()?, rd.weight()?, rd.weight()?];
            if p[0].abs() > 230.
                || p[1].abs() > 200.
                || !(1400.0..1900.).contains(&p[2])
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
            joints.extend(links);
            weights.push(w);
        }
        let mut faces = Vec::with_capacity(m);
        for _ in 0..m {
            let tri = [rd.int()?, rd.int()?, rd.int()?];
            if tri.iter().any(|&i| i as usize >= n)
                || tri[0] == tri[1]
                || tri[1] == tri[2]
                || tri[0] == tri[2]
            {
                return Err(error());
            }
            faces.push(tri);
        }
        out.push(Part {
            name,
            rest_mm,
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
        assert_eq!(parts().unwrap().len(), 11);
        let mut bytes = PACK.to_vec();
        assert!(decode(&bytes[1..]).is_err());
        let n = bytes.len();
        bytes[n - 1] ^= 1;
        assert!(decode(&bytes).is_err());
        assert!(decode(&[]).is_err());
    }
}
