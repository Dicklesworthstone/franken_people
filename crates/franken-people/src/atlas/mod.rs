//! Offline anatomical reference. Decode only selected structures. Keep source
//! coordinates, inferred labels and fitted geometry separate all the way to export.
use crate::{Error, Point, Result, digest, math::bounds};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit as inflate;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
mod column;
mod export;
#[cfg(test)]
mod hip_tests;
mod limb;
mod transfer;
pub(crate) use limb::{shoulder_distance, support_arms};
pub use transfer::{Binding, METHOD, Registration, RegistrationReport};

pub const ATLAS_SHA256: &str = "3ec8459325c1b871209d849771ccc1478c27cb7c895745d072eea6086afe3e8b";
pub const CREDIT: &str = "Original FrankenPeople solids authored with Sculta";
pub const SOURCE: &str = "https://github.com/Dicklesworthstone/franken_people";
pub const LICENSE: &str = "MIT with OpenAI/Anthropic Rider (see LICENSE)";
pub const ELEMENT_COUNT: usize = 345;
/// Exact length of the pinned anatomy pack, including its index.
pub const ATLAS_BYTES: usize = 5_742_156;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Element {
    /// Stable, unique atomic mesh key. Several elements may share one concept.
    pub id: String,
    pub concept: String,
    pub name: String,
    /// Primary controlling joint in the original rig.
    main_joint: u8,
    /// Optional second joint and two rest attachment stations, in metres.
    span: Option<(u8, [Point; 2])>,
    /// Named place on the pelvis where a hip muscle starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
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
    bytes: Cow<'a, [u8]>,
    payload: usize,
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
        "Regenerate assets/anatomy.fpsolid with tools/build_atlas.py.",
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

impl Atlas<'static> {
    /// Take the original buffer with its verified index. Keep mesh blocks
    /// compressed until requested, just as for a borrowed pack.
    pub fn open_owned(data: Vec<u8>) -> Result<Self> {
        Self::parse(Cow::Owned(data))
    }
}

impl<'a> Atlas<'a> {
    pub fn open(data: &'a [u8]) -> Result<Self> {
        Self::parse(Cow::Borrowed(data))
    }

    fn parse(data: Cow<'a, [u8]>) -> Result<Self> {
        if data.len() != ATLAS_BYTES
            || !data.starts_with(b"SCLANAT2")
            || digest(&data) != ATLAS_SHA256
        {
            return Err(bad());
        }
        let n = u32::from_le_bytes(data[8..12].try_into().map_err(|_| bad())?) as usize;
        let (block, bytes) = data[12..].split_at_checked(n).ok_or_else(bad)?;
        let raw = inflate(block, 4_194_304).map_err(|_| bad())?;
        let index: Index = serde_json::from_slice(&raw).map_err(|_| bad())?;
        if index.credit != CREDIT || index.parts.len() != ELEMENT_COUNT || index.groups.len() != 35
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
                || p.id.is_empty()
                || p.layer.is_empty()
                || usize::from(p.main_joint) >= crate::JOINTS
                || p.span.is_some_and(|(last, [a, b])| {
                    usize::from(last) >= crate::JOINTS || crate::math::dist(a, b) < 1e-6
                })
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
            payload: data.len() - bytes.len(),
            bytes: data,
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
    /// Exact group identifiers expand to all member meshes, with duplicates removed.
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
            // Anatomical terms are often only in the ID, such as ACETABULAR_LABRUM_L.
            let id = key.replace([' ', '-'], "_");
            let mut found = false;
            for p in self.elements() {
                if p.concept == key || p.name.to_lowercase().contains(&q) || p.id.contains(&id) {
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

    /// Independent zlib streams of signed micrometres followed by u16 faces.
    pub fn mesh(&self, id: &str) -> Result<Mesh> {
        let p = self.element(id)?;
        let n = p.vertices;
        let len = n * 12 + p.triangles * 6;
        let start = self.payload + p.offset;
        let block = inflate(&self.bytes[start..start + p.length], len).map_err(|_| bad())?;
        if block.len() != len {
            return Err(bad());
        }
        let (pos, idx) = block.split_at(n * 12);
        let vertices = pos
            .as_chunks::<12>()
            .0
            .iter()
            .map(|row| {
                std::array::from_fn(|i| {
                    let k = 4 * i;
                    f64::from(i32::from_le_bytes([
                        row[k],
                        row[k + 1],
                        row[k + 2],
                        row[k + 3],
                    ])) / 1e6
                })
            })
            .collect();
        let mut triangles = Vec::with_capacity(p.triangles);
        for row in idx.as_chunks::<6>().0 {
            let tri: [u32; 3] = std::array::from_fn(|i| {
                u32::from(u16::from_le_bytes([row[i * 2], row[i * 2 + 1]]))
            });
            if tri.iter().any(|&i| i as usize >= n)
                || tri[0] == tri[1]
                || tri[1] == tri[2]
                || tri[2] == tri[0]
            {
                return Err(bad());
            }
            triangles.push(tri);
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
    use crate::{Body, EXAMPLE_ADULT, EXAMPLE_CHILD, Pose, math::*, parse};
    const PACK: &[u8] = include_bytes!("../../../../assets/anatomy.fpsolid");

    #[test]
    fn owned_pack_keeps_the_original_buffer_and_decodes_the_same_meshes() {
        let borrowed = Atlas::open(PACK).unwrap();
        let bytes = PACK.to_vec();
        let start = bytes.as_ptr();
        let owned = Atlas::open_owned(bytes).unwrap();
        assert_eq!(owned.bytes.as_ptr(), start);
        for index in [0, ELEMENT_COUNT / 2, ELEMENT_COUNT - 1, 0] {
            let key = &borrowed.elements()[index].id;
            let a = borrowed.mesh(key).unwrap();
            let b = owned.mesh(key).unwrap();
            assert_eq!(a.vertices, b.vertices);
            assert_eq!(a.triangles, b.triangles);
        }
        let mut changed = PACK.to_vec();
        changed[ATLAS_BYTES - 1] ^= 1;
        assert!(Atlas::open_owned(changed).is_err());
        assert!(Atlas::open_owned(vec![0; ATLAS_BYTES + 1]).is_err());
    }

    #[test]
    fn trusted_bounds_names_and_groups() {
        assert!(Atlas::open(&PACK[..11]).is_err());
        let mut wrong = PACK.to_vec();
        wrong[8] ^= 1;
        assert!(Atlas::open(&wrong).is_err());
        let a = Atlas::open(PACK).unwrap();
        assert_eq!(a.select(&["bone"], &["femur"]).unwrap().len(), 2);
        assert_eq!(a.element("FEMUR_L").unwrap().laterality(), Some("left"));
        assert!(a.select(&[], &["femur", "phantom part"]).is_err());
        for term in ["acetabular labrum", "ACETABULAR_LABRUM", "socket rim"] {
            assert_eq!(a.select(&[], &[term]).unwrap().len(), 2, "{term}");
        }
        assert_eq!(a.select(&[], &["ribs", "ribs"]).unwrap().len(), 24);
        let [low, high] = a.mesh("FEMUR_L").unwrap().bounds_m();
        assert!(
            low[0] > 0.04
                && high[0] < 0.18
                && (0.47..0.52).contains(&low[2])
                && (0.95..0.98).contains(&high[2])
        );
    }

    #[test]
    fn every_solid_is_closed_consistently_wound_and_positive() {
        let a = Atlas::open(PACK).unwrap();
        for e in a.elements() {
            let m = a.mesh(&e.id).unwrap();
            let mut edges = BTreeSet::new();
            let mut volume6 = 0.;
            for tri in &m.triangles {
                let [x, y, z] = tri.map(|i| m.vertices[i as usize]);
                assert!(length(cross(sub(y, x), sub(z, x))) > 1e-15, "{}", e.id);
                volume6 += dot(x, cross(y, z));
                for i in 0..3 {
                    assert!(edges.insert((tri[i], tri[(i + 1) % 3])), "{}", e.id)
                }
            }
            assert!(
                edges.iter().all(|&(i, j)| edges.contains(&(j, i))) && volume6 > 0.,
                "{}",
                e.id
            );
        }
    }

    #[test]
    fn rigid_bones_retain_lengths_and_spans_follow_two_joints() {
        let a = Atlas::open(PACK).unwrap();
        for desc in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let r = Registration::new(&b);
            let f = b.pose(&Pose::preset("squat").unwrap()).unwrap();
            for e in a.elements() {
                let m = a.mesh(&e.id).unwrap();
                let binding = r.bind(e, &m);
                let posed = r.pose(&binding, &f).unwrap();
                assert!(posed.iter().flatten().all(|x| x.is_finite()));
                if e.layer == "disc" {
                    // It hangs between two bones and has to give.
                    assert!(binding.iter().all(|v| v.upper.is_some()), "{}", e.id);
                } else if e.span.is_none() {
                    for i in (1..binding.len()).step_by(13) {
                        assert!(
                            (dist(posed[i], posed[0]) - dist(binding[i].rest_m, binding[0].rest_m))
                                .abs()
                                < 1e-10,
                            "{}",
                            e.id
                        );
                    }
                } else {
                    assert!(binding.iter().any(|v| v.weights[1] > 0.), "{}", e.id);
                }
            }
        }
    }

    /// Blending both ends along the whole length once carried these muscles up to 53 mm
    /// out of a seated thigh. The same blend is the control here.
    #[test]
    fn muscles_stay_with_the_limb_around_them() {
        let a = Atlas::open(PACK).unwrap();
        for desc in [
            EXAMPLE_ADULT,
            "26y woman 165cm 60kg",
            "40y man 178cm 130kg",
            EXAMPLE_CHILD,
        ] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let r = Registration::new(&b);
            for name in ["stand", "seated", "squat"] {
                let f = b.pose(&Pose::preset(name).unwrap()).unwrap();
                let skin = b.collider(&f).unwrap();
                let (mut out, mut deepest) = ([0; 2], [0_f64; 2]);
                for e in a.elements() {
                    if e.span.is_none() || e.layer == "ligament" {
                        continue;
                    }
                    let m = a.mesh(&e.id).unwrap();
                    let straight = Element {
                        layer: "ligament".into(),
                        ..e.clone()
                    };
                    for (i, part) in [e, &straight].into_iter().enumerate() {
                        let posed = r.pose(&r.bind(part, &m), &f).unwrap();
                        let c = skin.containment(&posed, posed.len()).unwrap();
                        out[i] += c.outside;
                        deepest[i] = deepest[i].max(c.largest_escape_m);
                    }
                }
                if name == "stand" {
                    assert!(deepest[0] < 0.004, "{desc} {deepest:?}");
                    continue;
                }
                assert!(deepest[0] < 0.004, "{desc} {name} {deepest:?}");
                assert!(3 * out[0] < 2 * out[1], "{desc} {name} {out:?}");
                assert!(deepest[1] > 2. * deepest[0], "{desc} {name} {deepest:?}");
            }
        }
    }

    /// Bones never blend, so a standing body shows whether they were drawn inside the skin.
    #[test]
    fn standing_bones_lie_inside_the_skin() {
        let a = Atlas::open(PACK).unwrap();
        for desc in [EXAMPLE_ADULT, "26y woman 165cm 60kg", EXAMPLE_CHILD] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let r = Registration::new(&b);
            let f = b.pose(&Pose::preset("stand").unwrap()).unwrap();
            let skin = b.collider(&f).unwrap();
            for e in a.elements().iter().filter(|e| e.layer == "bone") {
                let m = a.mesh(&e.id).unwrap();
                let posed = r.pose(&r.bind(e, &m), &f).unwrap();
                let c = skin.containment(&posed, 600).unwrap();
                assert!(
                    c.largest_escape_m < 0.001,
                    "{desc} {} {}/{} {} m",
                    e.id,
                    c.outside,
                    c.tested,
                    c.largest_escape_m
                );
            }
        }
    }

    /// A closed solid seen from above as columns of square cells: in each, the heights at which
    /// the surface is crossed, sorted, so that pairs bound the inside.
    fn columns(
        points: &[Point],
        triangles: &[[u32; 3]],
        cell: f64,
    ) -> BTreeMap<(i64, i64), Vec<f64>> {
        let mut out: BTreeMap<_, Vec<f64>> = BTreeMap::new();
        for tri in triangles {
            let [a, b, c] = tri.map(|i| points[i as usize]);
            let det = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
            if det.abs() < 1e-18 {
                continue;
            }
            let range = |k: usize| {
                let lo = a[k].min(b[k]).min(c[k]) / cell - 0.5;
                let hi = a[k].max(b[k]).max(c[k]) / cell - 0.5;
                (lo.ceil() as i64)..=(hi.floor() as i64)
            };
            for i in range(0) {
                for j in range(1) {
                    let (x, y) = ((i as f64 + 0.5) * cell, (j as f64 + 0.5) * cell);
                    let u = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / det;
                    let v = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / det;
                    if u >= 0. && v >= 0. && u + v <= 1. {
                        let z = u * a[2] + v * b[2] + (1. - u - v) * c[2];
                        out.entry((i, j)).or_default().push(z);
                    }
                }
            }
        }
        // A column through a shared edge or vertex can count it twice; leave such columns out.
        out.retain(|_, zs| {
            zs.sort_by(f64::total_cmp);
            zs.len() % 2 == 0
        });
        out
    }

    /// Volume two solids share, in cubic metres.
    fn shared(
        x: &BTreeMap<(i64, i64), Vec<f64>>,
        y: &BTreeMap<(i64, i64), Vec<f64>>,
        cell: f64,
    ) -> f64 {
        let mut height = 0.;
        for (key, a) in x {
            let Some(b) = y.get(key) else { continue };
            for p in a.chunks(2) {
                for q in b.chunks(2) {
                    height += (p[1].min(q[1]) - p[0].max(q[0])).max(0.);
                }
            }
        }
        height * cell * cell
    }

    /// The lungs, the airway and the diaphragm are drawn 3 mm inside the ribs, cartilages,
    /// breastbone, collarbones, spine and each other. Fitted to other people and standing, they
    /// keep clear of all of them. Columns of 2 mm see a crossing that eats the whole margin.
    #[test]
    fn chest_organs_keep_clear_of_the_cage_and_each_other() {
        const CELL: f64 = 0.002;
        let a = Atlas::open(PACK).unwrap();
        let organs = ["LUNG_L", "LUNG_R", "TRACHEA", "DIAPHRAGM"];
        let wall = |e: &&Element| {
            e.layer == "disc"
                || ["RIB_", "CARTILAGE_", "STERNUM", "CLAVICLE"]
                    .iter()
                    .any(|w| e.id.starts_with(w))
                || (e.layer == "bone" && e.id.starts_with('T') && e.id[1..].parse::<u8>().is_ok())
        };
        let cage: Vec<&Element> = a.elements().iter().filter(wall).collect();
        assert!(cage.len() > 80, "{}", cage.len());
        for desc in [
            EXAMPLE_ADULT,
            "26y woman 165cm 60kg",
            "40y man 178cm 130kg",
            EXAMPLE_CHILD,
        ] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let r = Registration::new(&b);
            let f = b.pose(&Pose::preset("stand").unwrap()).unwrap();
            let solid = |e: &Element| {
                let m = a.mesh(&e.id).unwrap();
                columns(&r.pose(&r.bind(e, &m), &f).unwrap(), &m.triangles, CELL)
            };
            let around: Vec<(&str, _)> = cage.iter().map(|e| (e.id.as_str(), solid(e))).collect();
            let inside: Vec<(&str, _)> = (organs.iter())
                .map(|&id| (id, solid(a.element(id).unwrap())))
                .collect();
            for (k, (id, x)) in inside.iter().enumerate() {
                for (other, y) in inside[k + 1..].iter().chain(&around) {
                    let ml = 1e6 * shared(x, y, CELL);
                    assert!(ml < 0.1, "{desc} {id} {other} {ml} mL");
                }
            }
        }
    }
}
