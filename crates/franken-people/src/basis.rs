//! The offline basis. Validate the entire immutable buffer before decoding any counts.
use crate::{Error, Point, Result, digest};
use serde::Deserialize;
use std::{collections::BTreeSet, sync::OnceLock};

pub const BASIS_SHA256: &str = "b9d54fd41b1b6f5faab18d7c4977cfc844e85a06d071db5e57628dd5feb83514";
const PACK: &[u8] = include_bytes!("../../../assets/default.fpbasis");
pub const VERTICES: usize = 13718;
pub const FACES: usize = 27420;
pub const JOINTS: usize = 163;
pub(crate) const POINTS: usize = VERTICES + 2 * JOINTS;
const SHAPES: usize = 72;
const MORPHS: usize = 12;
pub(crate) const STRIDE: usize = 9;
static MODEL: OnceLock<Result<Basis>> = OnceLock::new();

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    names: Vec<String>,
    parents: Vec<i32>,
    morphs: Vec<String>,
    waist: Vec<usize>,
}

/// Each row includes every influence from the source. Order is decreasing weight.
#[derive(Debug, Clone, Copy)]
pub struct Influence {
    pub joints: [u8; STRIDE],
    pub weights: [f64; STRIDE],
}

pub(crate) struct Basis {
    pub(crate) names: Vec<String>,
    pub(crate) parents: Vec<Option<usize>>,
    pub(crate) waist: Vec<usize>,
    pub(crate) faces: Vec<[u16; 3]>,
    pub(crate) influences: Vec<Influence>,
    points: Vec<[i16; 3]>,
}

fn asset_error() -> Error {
    Error::new(
        "asset",
        "The body basis failed verification",
        "Restore the pinned assets/default.fpbasis or regenerate it using tools/build_basis.py.",
    )
}

pub fn verify_basis(bytes: &[u8]) -> Result<()> {
    if bytes.len() != 8_627_359 || !bytes.starts_with(b"FPBASIS1") || digest(bytes) != BASIS_SHA256
    {
        return Err(asset_error());
    }
    Ok(())
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn read<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (first, rest) = self.0.split_at_checked(N).ok_or_else(asset_error)?;
        self.0 = rest;
        first.try_into().map_err(|_| asset_error())
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.read()?))
    }
}
impl Basis {
    fn read(bytes: &[u8]) -> Result<Self> {
        verify_basis(bytes)?;
        let mut r = Reader(&bytes[8..]);
        let len = u32::from_le_bytes(r.read()?) as usize;
        let (json, rest) = r.0.split_at_checked(len).ok_or_else(asset_error)?;
        let h: Header = serde_json::from_slice(json).map_err(|_| asset_error())?;
        r.0 = rest;
        if h.names.len() != JOINTS
            || h.names.iter().collect::<BTreeSet<_>>().len() != JOINTS
            || h.parents.len() != JOINTS
            || h.names[0] != "root"
            || h.parents[0] != -1
            || h.waist.len() < 3
            || h.waist.iter().any(|&i| i >= VERTICES)
            || h.morphs
                != [
                    "upperleg-height",
                    "lowerleg-height",
                    "upperarm-length",
                    "lowerarm-length",
                    "waist-circ",
                    "hips-circ",
                    "shoulder-dist",
                    "bust-circ",
                    "calf-circ",
                    "thigh-circ",
                    "neck-circ",
                    "napetowaist-dist",
                ]
        {
            return Err(asset_error());
        }
        let mut parents = vec![None];
        for (i, p) in h.parents.into_iter().enumerate().skip(1) {
            if p < 0 || p as usize >= i {
                return Err(asset_error());
            }
            parents.push(Some(p as usize));
        }
        let mut faces = Vec::with_capacity(FACES);
        for _ in 0..FACES {
            let t = [r.u16()?, r.u16()?, r.u16()?];
            if t.iter().any(|&i| usize::from(i) >= VERTICES)
                || t[0] == t[1]
                || t[0] == t[2]
                || t[1] == t[2]
            {
                return Err(asset_error());
            }
            faces.push(t);
        }
        let mut influences = Vec::with_capacity(VERTICES);
        for _ in 0..VERTICES {
            let joints: [u8; STRIDE] = r.read()?;
            if joints.iter().any(|&j| usize::from(j) >= JOINTS) {
                return Err(asset_error());
            }
            influences.push(Influence {
                joints,
                weights: [0.; STRIDE],
            });
        }
        for row in &mut influences {
            for w in &mut row.weights {
                *w = f64::from(r.u16()?);
            }
            let total: f64 = row.weights.iter().sum();
            if (total - 65535.).abs() > 5. || row.weights.windows(2).any(|p| p[1] > p[0]) {
                return Err(asset_error());
            }
            for w in &mut row.weights {
                *w /= total;
            }
        }
        let count = (SHAPES + 2 * MORPHS) * POINTS;
        if r.0.len() != count * 6 {
            return Err(asset_error());
        }
        let points = r
            .0
            .as_chunks::<6>()
            .0
            .iter()
            .map(|raw| std::array::from_fn(|i| i16::from_le_bytes([raw[2 * i], raw[2 * i + 1]])))
            .collect();
        Ok(Self {
            names: h.names,
            parents,
            waist: h.waist,
            faces,
            influences,
            points,
        })
    }

    pub(crate) fn get() -> Result<&'static Self> {
        MODEL
            .get_or_init(|| Self::read(PACK))
            .as_ref()
            .map_err(Clone::clone)
    }

    pub(crate) fn accumulate(&self, points: &mut [Point], row: usize, weight: f64) {
        if weight == 0. {
            return;
        }
        let s = weight / 20_000.;
        for (p, v) in points
            .iter_mut()
            .zip(&self.points[row * POINTS..(row + 1) * POINTS])
        {
            for i in 0..3 {
                p[i] += f64::from(v[i]) * s;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_storage_and_skin() {
        let b = Basis::get().unwrap();
        assert_eq!(b.faces.len(), FACES);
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
