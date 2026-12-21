//! Offline anatomical reference. Decode only selected structures. Keep source
//! coordinates, inferred labels and fitted geometry separate all the way to export.
use crate::{Error, Point, Result, digest, math::bounds};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit as inflate;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
mod export;
mod transfer;
pub use transfer::{Binding, METHOD, Registration, RegistrationReport};

pub const ATLAS_SHA256: &str = "b6a7eef32671eff89891a74225a92a8351c3e0c0349d968e336c6ae2c4771293";
pub const CREDIT: &str = "BodyParts3D, © The Database Center for Life Science licensed under CC Attribution 4.0 International";
pub const SOURCE: &str = "https://dbarchive.biosciencedbc.jp/data/bodyparts3d/LATEST/README_e.html";
pub const LICENSE: &str = "https://creativecommons.org/licenses/by/4.0/";
pub const ELEMENT_COUNT: usize = 2234;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Element {
    /// Stable, unique atomic mesh key. Several elements may share one concept.
    pub id: String,
    pub concept: String,
    pub name: String,
    /// True if the source header lacked a name and a containing group was used.
    pub group_label: bool,
    pub layer: String,
    pub vertices: usize,
    pub triangles: usize,
    #[serde(skip_serializing)]
    offset: usize,
    #[serde(skip_serializing)]
    length: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub members: Vec<String>,
}
#[derive(Deserialize)]
struct Index {
    credit: String,
    parts: Vec<Element>,
    groups: BTreeMap<String, Group>,
}

/// The index is verified against a digest independent of the input bytes.
pub struct Atlas<'a> {
    index: Index,
    by_id: BTreeMap<String, usize>,
    bytes: &'a [u8],
}
#[derive(Debug, Clone)]
pub struct Mesh {
    pub vertices: Vec<Point>,
    pub triangles: Vec<[u32; 3]>,
}
impl Mesh {
    pub fn bounds_m(&self) -> [Point; 2] {
        bounds(&self.vertices)
    }
}

fn bad() -> Error {
    Error::new(
        "asset",
        "The anatomical atlas failed verification",
        "Regenerate assets/bodyparts3d.fpatlas from the pinned 4.0 archive.",
    )
}
fn missing(q: &str) -> Error {
    Error::new(
        "not_found",
        format!("No anatomical element matches {q:?}"),
        "Use people anatomy --search femur or list available layers with people anatomy --json.",
    )
}

impl Element {
    pub fn laterality(&self) -> Option<&'static str> {
        let name = self.name.to_ascii_lowercase();
        match (name.contains("left"), name.contains("right")) {
            (true, false) => Some("left"),
            (false, true) => Some("right"),
            _ => None,
        }
    }
}

impl<'a> Atlas<'a> {
    pub fn open(data: &'a [u8]) -> Result<Self> {
        if data.len() != 38_391_090
            || !data.starts_with(b"FPATLAS1")
            || digest(data) != ATLAS_SHA256
        {
            return Err(bad());
        }
        let n = u32::from_le_bytes(data[8..12].try_into().map_err(|_| bad())?) as usize;
        let (block, bytes) = data[12..].split_at_checked(n).ok_or_else(bad)?;
        let raw = inflate(block, 4_194_304).map_err(|_| bad())?;
        let index: Index = serde_json::from_slice(&raw).map_err(|_| bad())?;
        if index.credit != CREDIT
            || index.parts.len() != ELEMENT_COUNT
            || index.groups.len() != 2905
        {
            return Err(bad());
        }
        let mut by_id = BTreeMap::new();
        let mut end = 0;
        for (i, p) in index.parts.iter().enumerate() {
            if p.offset != end
                || p.length == 0
                || p.vertices < 3
                || p.triangles == 0
                || p.name.is_empty()
                || by_id.insert(p.id.clone(), i).is_some()
            {
                return Err(bad());
            }
            end = end.checked_add(p.length).ok_or_else(bad)?;
        }
        if end != bytes.len()
            || index
                .groups
                .values()
                .any(|g| g.members.is_empty() || g.members.iter().any(|id| !by_id.contains_key(id)))
        {
            return Err(bad());
        }
        Ok(Self {
            index,
            by_id,
            bytes,
        })
    }
    pub fn elements(&self) -> &[Element] {
        &self.index.parts
    }
    pub fn element(&self, id: &str) -> Result<&Element> {
        self.by_id
            .get(id)
            .map(|&i| &self.elements()[i])
            .ok_or_else(|| missing(id))
    }
    pub fn groups(&self) -> &BTreeMap<String, Group> {
        &self.index.groups
    }
    pub fn layers(&self) -> BTreeMap<&str, usize> {
        let mut result = BTreeMap::new();
        for p in self.elements() {
            *result.entry(p.layer.as_str()).or_insert(0) += 1;
        }
        result
    }

    /// Layers use OR. Terms use OR. When both are supplied their intersection is returned.
    /// Exact FMA identifiers expand to all member meshes, with duplicates removed.
    pub fn select(&self, layers: &[&str], terms: &[&str]) -> Result<Vec<&Element>> {
        let allowed = self.layers();
        let mut kinds = BTreeSet::new();
        for layer in layers {
            let name = match *layer {
                "bones" | "skeleton" => "bone",
                "muscles" => "muscle",
                "tendons" => "tendon",
                "ligaments" => "ligament",
                "arteries" => "artery",
                "veins" => "vein",
                "nerves" => "nerve",
                "teeth" => "tooth",
                "discs" => "disc",
                x => x,
            };
            if name == "all" {
                kinds.extend(allowed.keys().copied());
            } else if allowed.contains_key(name) {
                kinds.insert(name);
            } else {
                return Err(Error::new(
                    "invalid_layer",
                    format!("Unknown layer {name:?}"),
                    format!(
                        "Choose all or {}.",
                        allowed.keys().copied().collect::<Vec<_>>().join(", ")
                    ),
                ));
            }
        }
        let mut ids = BTreeSet::new();
        for term in terms {
            let q = term.trim().to_lowercase();
            if q.is_empty() || q.len() > 128 {
                return Err(missing(term));
            }
            let key = q.to_ascii_uppercase();
            if let Some(g) = self.groups().get(&key) {
                ids.extend(g.members.iter());
                continue;
            }
            if let Some(&i) = self.by_id.get(&key) {
                ids.insert(&self.elements()[i].id);
                continue;
            }
            let mut found = false;
            for p in self.elements() {
                if p.concept == key || p.name.to_lowercase().contains(&q) {
                    ids.insert(&p.id);
                    found = true;
                }
            }
            for g in self.groups().values() {
                if g.name.eq_ignore_ascii_case(&q) {
                    ids.extend(g.members.iter());
                    found = true;
                }
            }
            if !found {
                return Err(missing(term));
            }
        }
        let selected = self
            .elements()
            .iter()
            .filter(|p| {
                (terms.is_empty() || ids.contains(&p.id))
                    && (layers.is_empty() || kinds.contains(p.layer.as_str()))
            })
            .collect::<Vec<_>>();
        if selected.is_empty() {
            return Err(missing(&terms.join(", ")));
        }
        Ok(selected)
    }

    /// Fixed-point coordinates are independently delta-coded per axis. The
    /// wrapping sums reverse the compiler's modular differences exactly.
    pub fn mesh(&self, id: &str) -> Result<Mesh> {
        let p = self.element(id)?;
        let n = p.vertices;
        let f = p.triangles;
        let width = if n <= 65535 { 2 } else { 4 };
        let len = n * 6 + f * 3 * width;
        let block = inflate(&self.bytes[p.offset..p.offset + p.length], len).map_err(|_| bad())?;
        if block.len() != len {
            return Err(bad());
        }
        let (pos, idx) = block.split_at(n * 6);
        let mut vertices = Vec::with_capacity(n);
        let mut acc = [0_i16; 3];
        for i in 0..n {
            let v = std::array::from_fn(|axis| {
                let k = i + axis * 2 * n;
                let d = i16::from_le_bytes([pos[k], pos[k + n]]);
                acc[axis] = acc[axis].wrapping_add(d);
                f64::from(acc[axis]) / 32000. + if axis == 2 { 0.8 } else { 0. }
            });
            vertices.push(v);
        }
        let mut triangles = Vec::with_capacity(f);
        let mut prev = [0_u32; 3];
        for i in 0..f {
            for (axis, v) in prev.iter_mut().enumerate() {
                let k = i + axis * width * f;
                let d = u32::from_le_bytes(std::array::from_fn(|plane| {
                    if plane < width { idx[k + f * plane] } else { 0 }
                }));
                *v = v.wrapping_add(d);
                if width == 2 {
                    *v &= 0xffff;
                }
                if *v as usize >= n {
                    return Err(bad());
                }
            }
            triangles.push(prev);
        }
        Ok(Mesh {
            vertices,
            triangles,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PACK: &[u8] = include_bytes!("../../../../assets/bodyparts3d.fpatlas");
    #[test]
    fn trusted_bounds_names_and_groups() {
        assert!(Atlas::open(&PACK[..11]).is_err());
        let mut wrong = PACK.to_vec();
        wrong[8] ^= 1;
        assert!(Atlas::open(&wrong).is_err());
        let a = Atlas::open(PACK).unwrap();
        assert_eq!(a.layers()["bone"], 203);
        assert_eq!(a.elements().iter().filter(|p| p.group_label).count(), 17);
        assert_eq!(a.select(&[], &["FMA7574", "FMA7574"]).unwrap().len(), 24);
        assert_eq!(a.select(&["bone"], &["femur"]).unwrap().len(), 2);
        assert_eq!(a.element("FJ3259").unwrap().laterality(), Some("left"));
        assert!(a.select(&[], &["femur", "phantom part"]).is_err());
        let [low, high] = a.mesh("FJ3259").unwrap().bounds_m();
        assert!((low[2] - 0.368056).abs() < 0.000016 && (high[2] - 0.834239).abs() < 0.000016);
        let skin = a.mesh("FJ2810").unwrap();
        assert!((skin.bounds_m()[1][2] - 1.64136).abs() < 0.000016);
    }
    #[test]
    fn every_indexed_element_decodes() {
        let a = Atlas::open(PACK).unwrap();
        let (mut nv, mut nt) = (0, 0);
        for part in a.elements() {
            let mesh = a.mesh(&part.id).unwrap();
            let [l, h] = mesh.bounds_m();
            assert!(
                l[0] > -0.34
                    && h[0] < 0.34
                    && l[1] > -0.25
                    && h[1] < 0.05
                    && l[2] > -0.08
                    && if part.id == "FJ2813" {
                        // The atlas hair reaches above the measured skin shell.
                        (h[2] - 1.65163).abs() < 0.000016
                    } else {
                        h[2] <= 1.641376
                    },
                "{}",
                part.id
            );
            nv += mesh.vertices.len();
            nt += mesh.triangles.len();
        }
        assert_eq!((nv, nt), (4_209_773, 6_681_030));
    }
}
