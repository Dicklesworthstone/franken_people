//! Original native Sculta construction. This decoder consumes no environmental data.
use crate::{Error, Point, Result, digest};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

pub const BASIS_SHA256: &str = "d21897f24ee290c9624d1c726b6fa1688c6e137a610223f195589ce9844624da";
pub const VERTICES: usize = 162777;
pub const FACES: usize = 325550;
pub const JOINTS: usize = 107;
const PACK: &[u8] = include_bytes!("../../../assets/body.fpsolid");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    joints: Vec<(String, i32, Point, Point)>,
    waist: Vec<usize>,
    regions: BTreeMap<String, Vec<[usize; 2]>>,
    vertices: usize,
    faces: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct Influence {
    pub joints: [u8; 9],
    pub weights: [f64; 9],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Region {
    Body,
    Leg,
    Foot,
    Arm,
    Head,
}

impl Region {
    pub(crate) fn joint(i: usize) -> Self {
        match i {
            2..=5 | 22..=25 => Self::Leg,
            6..=20 | 26..=40 => Self::Foot,
            49..=73 | 75..=99 => Self::Arm,
            103..=106 => Self::Head,
            _ => Self::Body,
        }
    }
}
pub(crate) struct Basis {
    pub(crate) junctions: crate::fair::Junctions,
    pub(crate) flexion: crate::flexion::Flexion,
    pub(crate) forms: [crate::form::Form; 2],
    pub(crate) joints: Vec<crate::Joint>,
    pub(crate) waist: Vec<usize>,
    pub(crate) faces: Vec<[u32; 3]>,
    construction: &'static [u8],
    pub(crate) influences: Vec<Influence>,
    pub(crate) points: Vec<Point>,
    pub(crate) regions: Vec<Region>,
}

pub(crate) fn asset_error() -> Error {
    Error::new(
        "asset",
        "Sculta construction failed verification",
        "Rebuild body.fpsolid from the matching tools/build_basis.py revision.",
    )
}

/// Validate this exact assembly, including every vertex, joint, influence and triangle.
pub fn verify_basis(bytes: &[u8]) -> Result<()> {
    if bytes.len() != PACK.len() || !bytes.starts_with(b"SCLBODY4") || digest(bytes) != BASIS_SHA256
    {
        return Err(asset_error());
    }
    Ok(())
}

pub(crate) struct Bytes<'a>(&'a [u8]);
impl Bytes<'_> {
    pub(crate) fn next<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (a, b) = self.0.split_at_checked(N).ok_or_else(asset_error)?;
        self.0 = b;
        a.try_into().map_err(|_| asset_error())
    }
    pub(crate) fn short(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.next()?))
    }
    fn index(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.next()?))
    }

    fn vertex(&mut self) -> Result<(Point, Influence)> {
        let mut p = [0.; 3];
        for v in &mut p {
            *v = f64::from(i32::from_le_bytes(self.next()?)) / 1e6;
        }
        let joints = self.next::<9>()?;
        let mut weights = [0.; 9];
        for v in &mut weights {
            *v = f64::from(self.short()?) / 65535.;
        }
        if joints.iter().any(|&i| usize::from(i) >= JOINTS)
            || (weights.iter().sum::<f64>() - 1.).abs() > 1e-12
            || weights.windows(2).any(|pair| pair[0] < pair[1])
        {
            return Err(asset_error());
        }
        Ok((p, Influence { joints, weights }))
    }
}

impl Basis {
    pub(crate) fn get() -> Result<&'static Self> {
        static DATA: OnceLock<Result<Basis>> = OnceLock::new();
        DATA.get_or_init(|| Self::read(PACK))
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The mass partition uses the authored segmentation, before any
    /// posing stencils. Borrow the original records in the embedded pack
    /// so the once-only cut needs no second array of skin weights.
    pub(crate) fn authored_skin(&self) -> impl Iterator<Item = Result<Influence>> {
        let mut bytes = Bytes(self.construction);
        (0..VERTICES).map(move |_| bytes.vertex().map(|(_, row)| row))
    }

    fn read(data: &'static [u8]) -> Result<Self> {
        verify_basis(data)?;
        let mut bytes = Bytes(&data[8..]);
        let n = u32::from_le_bytes(bytes.next()?) as usize;
        let (header, rest) = bytes.0.split_at_checked(n).ok_or_else(asset_error)?;
        bytes.0 = rest;
        let h: Header = serde_json::from_slice(header).map_err(|_| asset_error())?;
        if h.joints.len() != JOINTS
            || h.vertices != VERTICES
            || h.faces != FACES
            || h.waist.len() < 3
            || h.waist.iter().any(|&i| i >= VERTICES)
            || h.joints.iter().map(|j| &j.0).collect::<BTreeSet<_>>().len() != JOINTS
        {
            return Err(asset_error());
        }
        let mut joints = Vec::with_capacity(JOINTS);
        for (i, (name, parent, head, tail)) in h.joints.into_iter().enumerate() {
            if (i == 0 && parent != -1)
                || (i != 0 && !(0..i as i32).contains(&parent))
                || head.iter().chain(&tail).any(|v| !v.is_finite())
            {
                return Err(asset_error());
            }
            joints.push(crate::Joint {
                name,
                parent: usize::try_from(parent).ok(),
                head_m: head.map(|x| x / 1000.),
                tail_m: tail.map(|x| x / 1000.),
            });
        }
        let mut labels = vec![None; VERTICES];
        for (tag, ranges) in h.regions {
            let region = match tag.as_str() {
                "body" => Region::Body,
                "skull" => Region::Head,
                "leg" => Region::Leg,
                "arm" | "digit0" | "digit1" | "digit2" | "digit3" | "digit4" => Region::Arm,
                "foot" | "toe0" | "toe1" | "toe2" | "toe3" | "toe4" => Region::Foot,
                _ => return Err(asset_error()),
            };
            for [a, b] in ranges {
                for cell in labels.get_mut(a..b).ok_or_else(asset_error)? {
                    if cell.replace(region).is_some() {
                        return Err(asset_error());
                    }
                }
            }
        }
        let regions = labels
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .ok_or_else(asset_error)?;
        let mut influences = Vec::with_capacity(VERTICES);
        let mut points = Vec::with_capacity(VERTICES);
        let records = bytes.0;
        for _ in 0..VERTICES {
            let (p, row) = bytes.vertex()?;
            influences.push(row);
            points.push(p);
        }
        let construction = &records[..records.len() - bytes.0.len()];
        let mut faces = Vec::with_capacity(FACES);
        for _ in 0..FACES {
            let f = [bytes.index()?, bytes.index()?, bytes.index()?];
            if f.iter().any(|&i| i as usize >= VERTICES)
                || f[0] == f[1]
                || f[1] == f[2]
                || f[0] == f[2]
            {
                return Err(asset_error());
            }
            faces.push(f);
        }
        let forms = crate::form::Form::read(&mut bytes)?;
        if !bytes.0.is_empty() {
            return Err(asset_error());
        }
        let junctions = crate::fair::Junctions::new(&points, &regions, &faces);
        junctions.shoulders(&mut influences)?;
        Ok(Self {
            junctions,
            construction,
            flexion: crate::flexion::Flexion::new(&points, &regions),
            forms,
            joints,
            waist: h.waist,
            faces,
            influences,
            points,
            regions,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_storage_and_skin() {
        let b = Basis::get().unwrap();
        assert_eq!(b.faces.len(), FACES);
        let highest = b.faces.iter().flatten().max().copied().unwrap();
        assert_eq!(highest as usize + 1, VERTICES);
        assert!(highest > u32::from(u16::MAX));
        for row in &b.influences {
            assert!((row.weights.iter().sum::<f64>() - 1.).abs() < 1e-12);
        }
        let mut copy = PACK.to_vec();
        copy[9] ^= 255;
        assert!(verify_basis(&copy).is_err());
        copy[9] ^= 255;
        copy[1_000_001] ^= 1;
        assert!(verify_basis(&copy).is_err());
        assert!(verify_basis(&PACK[..5000]).is_err());
    }
}
