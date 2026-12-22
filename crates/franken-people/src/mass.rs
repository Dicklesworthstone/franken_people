//! Segment mass, centre and inertia by exact integration over closed pieces of the fitted
//! surface, then whole-body balance over the posed skin. Tissue density is uniform unless
//! a segment's mass is supplied.
use crate::{
    Body, Error, Frame, JOINTS, Point, Result, Sex, Side,
    basis::{Basis, asset_error},
    linear::eigen,
    math::*,
};
use serde::Serialize;
use std::{collections::BTreeMap, sync::OnceLock};

pub(crate) type Tensor = [[f64; 3]; 3];

/// Skin this close to the ground carries load. The foot arch stays outside it.
pub const CONTACT_BAND_M: f64 = 0.006;

/// Name, side, the joint at the proximal end and the joint whose frame carries the segment.
pub(crate) const SEGMENTS: [(&str, Option<Side>, usize, usize); 15] = [
    ("pelvis", None, 0, 0),
    ("torso", None, 43, 45),
    ("head", None, 100, 103),
    ("upper_arm", Some(Side::Left), 50, 50),
    ("forearm", Some(Side::Left), 52, 52),
    ("hand", Some(Side::Left), 54, 54),
    ("upper_arm", Some(Side::Right), 76, 76),
    ("forearm", Some(Side::Right), 78, 78),
    ("hand", Some(Side::Right), 80, 80),
    ("thigh", Some(Side::Left), 2, 2),
    ("shank", Some(Side::Left), 4, 4),
    ("foot", Some(Side::Left), 6, 6),
    ("thigh", Some(Side::Right), 22, 22),
    ("shank", Some(Side::Right), 24, 24),
    ("foot", Some(Side::Right), 26, 26),
];

/// Volume with its first and second moments about the origin.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Moments {
    pub volume: f64,
    first: Point,
    second: Tensor,
}

impl Moments {
    /// Add the signed tetrahedron between the origin and one outward triangle.
    pub(crate) fn triangle(&mut self, a: Point, b: Point, c: Point) {
        // Cross the two short edges before projecting onto the origin
        // vector. On dense meshes the products of two world coordinates
        // can agree to many places even for a well-shaped triangle.
        let v = dot(a, cross(sub(b, a), sub(c, a))) / 6.;
        let s = add(add(a, b), c);
        self.volume += v;
        self.first = add(self.first, mul(s, v / 4.));
        for i in 0..3 {
            for j in 0..3 {
                self.second[i][j] +=
                    v / 20. * (a[i] * a[j] + b[i] * b[j] + c[i] * c[j] + s[i] * s[j]);
            }
        }
    }
    pub(crate) fn surface(v: &[Point], faces: impl Iterator<Item = [u32; 3]>) -> Self {
        let mut m = Self::default();
        for f in faces {
            let [a, b, c] = f.map(|i| v[i as usize]);
            m.triangle(a, b, c);
        }
        m
    }
    pub(crate) fn centre(&self) -> Point {
        mul(self.first, 1. / self.volume)
    }
    /// Inertia about the centroid for a given total mass.
    pub(crate) fn inertia(&self, mass: f64) -> Tensor {
        let c = self.centre();
        let mut cov = [[0.; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                cov[i][j] = (self.second[i][j] / self.volume - c[i] * c[j]) * mass;
            }
        }
        let trace = cov[0][0] + cov[1][1] + cov[2][2];
        let mut out = [[0.; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                out[i][j] = f64::from(u8::from(i == j)) * trace - cov[i][j];
            }
        }
        out
    }
}

/// Inertia of a point mass at `r`, used to shift a tensor to another centre.
pub(crate) fn offset(mass: f64, r: Point) -> Tensor {
    let mut out = [[0.; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = mass * (f64::from(u8::from(i == j)) * dot(r, r) - r[i] * r[j]);
        }
    }
    out
}

pub(crate) fn plus(a: Tensor, b: Tensor) -> Tensor {
    let mut out = a;
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] += b[i][j];
        }
    }
    out
}

struct Cap {
    /// Segments on both sides. Edges run in the direction used by the first one's skin.
    sides: [usize; 2],
    edges: Vec<[u32; 2]>,
    ring: Vec<u32>,
}

/// Every skin triangle belongs to one segment. Shared caps close the cuts, so the
/// pieces are disjoint and their volumes add up to the body without a remainder.
struct Partition {
    faces: Vec<u8>,
    caps: Vec<Cap>,
}

fn owner() -> [u8; JOINTS] {
    let mut own = [0_u8; JOINTS];
    if let Ok(basis) = Basis::get() {
        for (i, joint) in basis.joints.iter().enumerate() {
            let inherited = joint.parent.map_or(0, |p| own[p]);
            own[i] = SEGMENTS
                .iter()
                .position(|s| s.2 == i)
                .map_or(inherited, |k| k as u8);
        }
    }
    own
}

fn partition() -> Result<&'static Partition> {
    static CUTS: OnceLock<Result<Partition>> = OnceLock::new();
    CUTS.get_or_init(|| {
        let basis = Basis::get()?;
        let own = owner();
        let shares: Vec<[f64; SEGMENTS.len()]> = basis
            .authored_skin()
            .map(|row| {
                let row = row?;
                let mut w = [0.; SEGMENTS.len()];
                for (&j, &x) in row.joints.iter().zip(&row.weights) {
                    w[usize::from(own[usize::from(j)])] += x;
                }
                Ok(w)
            })
            .collect::<Result<_>>()?;
        let faces: Vec<u8> = basis
            .faces
            .iter()
            .map(|f| {
                let total = |k: usize| f.iter().map(|&v| shares[v as usize][k]).sum::<f64>();
                (0..SEGMENTS.len()).fold(0, |best, k| if total(k) > total(best) { k } else { best })
                    as u8
            })
            .collect();
        close(&basis.faces, &faces).map(|caps| Partition { faces, caps })
    })
    .as_ref()
    .map_err(Clone::clone)
}

fn close(triangles: &[[u32; 3]], labels: &[u8]) -> Result<Vec<Cap>> {
    let mut edges = std::collections::HashMap::with_capacity(3 * triangles.len());
    for (f, &label) in triangles.iter().zip(labels) {
        for (a, b) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
            if edges.insert((a, b), label).is_some() {
                return Err(asset_error());
            }
        }
    }
    let mut cuts = BTreeMap::<(u8, u8), Vec<[u32; 2]>>::new();
    for (&(a, b), &label) in &edges {
        let other = *edges.get(&(b, a)).ok_or_else(asset_error)?;
        if label < other {
            cuts.entry((label, other)).or_default().push([a, b]);
        }
    }
    cuts.into_iter()
        .map(|((first, second), mut edges)| {
            edges.sort_unstable();
            let ring: Vec<u32> = edges.iter().map(|e| e[0]).collect();
            let mut degree = BTreeMap::<u32, i32>::new();
            for [a, b] in &edges {
                *degree.entry(*a).or_default() += 1;
                *degree.entry(*b).or_default() -= 1;
            }
            let ends: Vec<_> = degree.into_iter().filter(|(_, d)| *d != 0).collect();
            // Three segments meet at the front and back of the crotch. Each cut there is an
            // open chain between the same two points. One shared chord closes all three.
            match ends.as_slice() {
                [] => {}
                [(a, 1), (b, -1)] | [(b, -1), (a, 1)] => edges.push([*b, *a]),
                _ => return Err(asset_error()),
            }
            Ok(Cap {
                sides: [usize::from(first), usize::from(second)],
                edges,
                ring,
            })
        })
        .collect()
}

fn pieces(v: &[Point], triangles: &[[u32; 3]], cuts: &Partition) -> [Moments; SEGMENTS.len()] {
    let mut out = [Moments::default(); SEGMENTS.len()];
    for (f, &label) in triangles.iter().zip(&cuts.faces) {
        let [a, b, c] = f.map(|i| v[i as usize]);
        out[usize::from(label)].triangle(a, b, c);
    }
    for cap in &cuts.caps {
        let centre = mul(
            cap.ring.iter().fold([0.; 3], |s, &i| add(s, v[i as usize])),
            1. / cap.ring.len() as f64,
        );
        for e in &cap.edges {
            let [a, b] = e.map(|i| v[i as usize]);
            out[cap.sides[0]].triangle(b, a, centre);
            out[cap.sides[1]].triangle(a, b, centre);
        }
    }
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct Segment {
    pub name: &'static str,
    pub side: Option<Side>,
    /// Rig joint at the proximal end.
    pub joint: String,
    pub volume_m3: f64,
    pub mass_kg: f64,
    pub mass_fraction: f64,
    /// Centre in the fitted bind posture.
    pub com_m: Point,
    /// The same centre measured from the proximal joint.
    pub com_from_joint_m: Point,
    /// About the segment's own centre, on the model axes.
    pub inertia_kg_m2: Tensor,
    pub principal_moments_kg_m2: [f64; 3],
    pub principal_axes: [Point; 3],
    #[serde(skip)]
    pub(crate) carrier: usize,
}

impl Segment {
    /// Name with its side, such as `left.thigh`.
    pub fn key(&self) -> String {
        key(self.name, self.side)
    }
    /// World centre in a posed frame. The segment moves rigidly with its joint.
    pub(crate) fn centre(&self, b: &Body, f: &Frame) -> Point {
        f.transform(b, self.carrier, self.com_m)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct MassModel {
    pub mass_kg: f64,
    /// Density of every segment without a supplied mass.
    pub density_kg_m3: f64,
    pub com_m: Point,
    pub inertia_kg_m2: Tensor,
    /// Sum of the segments minus the requested total. Zero apart from rounding.
    pub closure_kg: f64,
    pub segments: Vec<Segment>,
    /// Adults only. The model's thighs are lighter than these means and its trunk is heavier.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub published: Vec<PublishedFraction>,
}

/// A mean over living young adults, measured with gamma rays (Zatsiorsky 1990) and adjusted
/// to joint centres (de Leva 1996, Journal of Biomechanics 29, 1223 to 1230).
#[derive(Debug, Clone, Serialize)]
pub struct PublishedFraction {
    pub part: &'static str,
    /// One limb for paired parts.
    pub mass_fraction: f64,
    pub published: f64,
}

/// Part, its segments on one side, and the published male and female fractions.
const PUBLISHED: [(&str, &[usize], [f64; 2]); 8] = [
    ("head", &[2], [0.0694, 0.0668]),
    ("trunk", &[0, 1], [0.4346, 0.4257]),
    ("upper_arm", &[3], [0.0271, 0.0255]),
    ("forearm", &[4], [0.0162, 0.0138]),
    ("hand", &[5], [0.0061, 0.0056]),
    ("thigh", &[9], [0.1416, 0.1478]),
    ("shank", &[10], [0.0433, 0.0481]),
    ("foot", &[11], [0.0137, 0.0129]),
];

fn key(name: &str, side: Option<Side>) -> String {
    side.map_or_else(|| name.into(), |s| format!("{}.{name}", s.name()))
}

fn segment(
    index: usize,
    body: &Body,
    piece: &Moments,
    density: f64,
    total: f64,
) -> Result<Segment> {
    let (name, side, joint, carrier) = SEGMENTS[index];
    if !(piece.volume.is_finite() && piece.volume > 0.) {
        return Err(Error::new(
            "invalid_mass",
            format!("The {name} encloses {} m³", piece.volume),
            "Report this subject. Every segment needs a positive volume.",
        ));
    }
    let mass_kg = density * piece.volume;
    let com_m = piece.centre();
    let inertia = piece.inertia(mass_kg);
    let axes = eigen(&inertia.map(|row| row.to_vec()));
    if axes.iter().any(|a| a.0 <= 0.) {
        return Err(Error::new(
            "invalid_mass",
            format!("The {name} inertia is not positive"),
            "Report this subject. Every principal moment must be positive.",
        ));
    }
    let at = |i: usize| -> Point { [axes[i].1[0], axes[i].1[1], axes[i].1[2]] };
    Ok(Segment {
        name,
        side,
        joint: body.joints[joint].name.clone(),
        volume_m3: piece.volume,
        mass_kg,
        mass_fraction: mass_kg / total,
        com_m,
        com_from_joint_m: sub(com_m, body.joints[joint].head_m),
        inertia_kg_m2: inertia,
        principal_moments_kg_m2: [axes[0].0, axes[1].0, axes[2].0],
        principal_axes: [at(0), at(1), at(2)],
        carrier,
    })
}

/// Centre and inertia of several rigid parts, by the parallel axis theorem.
fn combine(parts: &[Segment]) -> (Point, Tensor) {
    let mass: f64 = parts.iter().map(|p| p.mass_kg).sum();
    let com = mul(
        parts
            .iter()
            .fold([0.; 3], |s, p| add(s, mul(p.com_m, p.mass_kg))),
        1. / mass,
    );
    let inertia = parts.iter().fold([[0.; 3]; 3], |s, p| {
        let shifted = offset(p.mass_kg, sub(p.com_m, com));
        plus(s, plus(p.inertia_kg_m2, shifted))
    });
    (com, inertia)
}

#[derive(Debug, Clone, Serialize)]
pub struct Balance {
    /// Centre of mass of the posed skin at uniform density.
    pub com_m: Point,
    /// Distance to the centre predicted by rigid segments.
    pub rigid_model_gap_mm: f64,
    /// Convex outline of the skin that touches the ground, in x and y.
    pub support_polygon_m: Vec<[f64; 2]>,
    pub support_area_m2: f64,
    /// From the projected centre to the nearest edge. Negative outside the outline.
    /// Null when nothing touches the ground.
    pub margin_m: Option<f64>,
    /// The body could hold this pose on its own contact with the ground. Always false when
    /// skin sinks further than `CONTACT_BAND_M`, because no real floor allows that pose.
    pub balanced: bool,
    /// Deepest skin below the ground plane.
    pub ground_penetration_m: f64,
    pub posed_volume_change: f64,
}

/// Convex hull in counterclockwise order.
pub(crate) fn hull(mut p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let turn = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let half = |points: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut chain: Vec<[f64; 2]> = Vec::new();
        for q in points {
            while chain.len() > 1 && turn(chain[chain.len() - 2], chain[chain.len() - 1], q) <= 0. {
                chain.pop();
            }
            chain.push(q);
        }
        chain.pop();
        chain
    };
    let mut out = half(&mut p.iter().copied());
    out.extend(half(&mut p.iter().rev().copied()));
    out
}

pub(crate) fn area(h: &[[f64; 2]]) -> f64 {
    (0..h.len())
        .map(|i| {
            let (a, b) = (h[i], h[(i + 1) % h.len()]);
            a[0] * b[1] - a[1] * b[0]
        })
        .sum::<f64>()
        / 2.
}

/// Signed distance to a counterclockwise outline, positive inside.
pub(crate) fn margin(h: &[[f64; 2]], p: [f64; 2]) -> Option<f64> {
    edge(h, p).map(|(_, m)| m)
}

/// Nearest point of an outline and the signed distance to it, positive inside.
pub(crate) fn edge(h: &[[f64; 2]], p: [f64; 2]) -> Option<([f64; 2], f64)> {
    if h.is_empty() {
        return None;
    }
    let mut inside = h.len() > 2;
    let mut nearest = (p, f64::INFINITY);
    for i in 0..h.len() {
        let (a, b) = (h[i], h[(i + 1) % h.len()]);
        let (d, r) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let len = d[0] * d[0] + d[1] * d[1];
        let t = if len > 0. {
            ((r[0] * d[0] + r[1] * d[1]) / len).clamp(0., 1.)
        } else {
            0.
        };
        let gap = (r[0] - t * d[0]).hypot(r[1] - t * d[1]);
        if gap < nearest.1 {
            nearest = ([a[0] + t * d[0], a[1] + t * d[1]], gap);
        }
        inside &= d[0] * r[1] - d[1] * r[0] >= 0.;
    }
    let (point, gap) = nearest;
    Some((point, if inside { gap } else { -gap }))
}

fn depth(skin: &[Point]) -> f64 {
    (-bounds(skin)[0][2]).max(0.)
}

impl Body {
    /// Mass properties of fifteen rigid segments. The total matches the requested mass.
    pub fn mass_model(&self) -> Result<MassModel> {
        self.mass_model_with(&BTreeMap::new())
    }

    /// Fix the mass of some segments, by keys such as `left.thigh`. The others share what
    /// is left of the requested mass in proportion to their volume.
    pub fn mass_model_with(&self, known: &BTreeMap<String, f64>) -> Result<MassModel> {
        let whole = Moments::surface(&self.vertices, self.triangles().iter().copied());
        let mass_kg = self.person.request.mass_kg;
        let names: Vec<String> = SEGMENTS.iter().map(|s| key(s.0, s.1)).collect();
        for (name, &kg) in known {
            if !names.contains(name) {
                return Err(Error::new(
                    "unknown_segment",
                    format!("No segment is called {name}"),
                    format!("Use one of {}.", names.join(", ")),
                ));
            }
            if !(kg.is_finite() && kg > 0.) {
                return Err(Error::new(
                    "invalid_mass",
                    format!("The {name} cannot weigh {kg} kg"),
                    "Supply a positive mass in kilograms.",
                ));
            }
        }
        let parts = pieces(&self.vertices, self.triangles(), partition()?);
        let supplied: f64 = known.values().sum();
        let left = mass_kg - supplied;
        let volume: f64 = parts
            .iter()
            .zip(&names)
            .filter(|(_, n)| !known.contains_key(*n))
            .map(|(p, _)| p.volume)
            .sum();
        // With every segment supplied nothing is left to absorb a difference.
        let complete = known.len() == names.len();
        if !complete && left <= 0. || complete && left.abs() > 1e-6 * mass_kg {
            return Err(Error::new(
                "invalid_mass",
                format!(
                    "The supplied segments weigh {supplied:.3} kg, which leaves {left:.3} kg of {mass_kg:.3} kg for the others"
                ),
                "Supply smaller segment masses or a larger body mass.",
            ));
        }
        let density = if complete {
            mass_kg / whole.volume
        } else {
            left / volume
        };
        let segments = parts
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let own = known.get(&names[i]).map_or(density, |kg| kg / m.volume);
                segment(i, self, m, own, mass_kg)
            })
            .collect::<Result<Vec<_>>>()?;
        let (com_m, inertia_kg_m2) = if known.is_empty() {
            (whole.centre(), whole.inertia(mass_kg))
        } else {
            combine(&segments)
        };
        let female = usize::from(self.person.request.sex == Sex::Female);
        let published = if known.is_empty() && self.person.request.age_years >= 18. {
            PUBLISHED
                .iter()
                .map(|(part, pieces, mean)| PublishedFraction {
                    part,
                    mass_fraction: pieces.iter().map(|&i| segments[i].mass_fraction).sum(),
                    published: mean[female],
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok(MassModel {
            mass_kg,
            density_kg_m3: density,
            com_m,
            inertia_kg_m2,
            closure_kg: segments.iter().map(|s| s.mass_kg).sum::<f64>() - mass_kg,
            segments,
            published,
        })
    }

    /// Deepest skin below a level ground at z = 0. Support modes place the ankles, so a
    /// knee or a hand can still end up under the floor.
    pub fn ground_penetration_m(&self, frame: &Frame) -> Result<f64> {
        Ok(depth(&self.skin_frame(frame)?))
    }

    /// Compare the centre of mass with the skin that touches a level ground at z = 0.
    pub fn balance(&self, frame: &Frame) -> Result<Balance> {
        let skin = self.skin_frame(frame)?;
        let whole = Moments::surface(&skin, self.triangles().iter().copied());
        let com = whole.centre();
        let model = self.mass_model()?;
        let rigid = mul(
            model.segments.iter().fold([0.; 3], |s, part| {
                add(s, mul(part.centre(self, frame), part.mass_kg))
            }),
            1. / model.segments.iter().map(|s| s.mass_kg).sum::<f64>(),
        );
        let support = hull(
            skin.iter()
                .filter(|v| v[2] <= CONTACT_BAND_M)
                .map(|v| [v[0], v[1]])
                .collect(),
        );
        let margin_m = margin(&support, [com[0], com[1]]);
        let sunk = depth(&skin);
        Ok(Balance {
            com_m: com,
            rigid_model_gap_mm: dist(com, rigid) * 1000.,
            support_area_m2: area(&support),
            support_polygon_m: support,
            margin_m,
            balanced: margin_m.is_some_and(|m| m > 0.) && sunk <= CONTACT_BAND_M,
            ground_penetration_m: sunk,
            posed_volume_change: whole.volume / self.report.volume_m3 - 1.,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, POSES, Pose, parse};

    fn solid(points: &[Point], faces: &[[u32; 3]]) -> Moments {
        Moments::surface(points, faces.iter().copied())
    }

    #[test]
    fn the_arm_cut_uses_the_construction_before_the_posing_stencil() {
        let b = Basis::get().unwrap();
        let cuts = partition().unwrap();
        let joints = owner();
        let authored: Vec<_> = b.authored_skin().collect::<Result<_>>().unwrap();
        assert_eq!(authored.len(), b.points.len());
        let mut seen = [0; 2];
        for (f, &segment) in b.faces.iter().zip(&cuts.faces) {
            if !f.iter().any(|&i| {
                let i = i as usize;
                authored[i].weights != b.influences[i].weights
                    || authored[i].joints != b.influences[i].joints
            }) {
                continue;
            }
            let mut share = [0.; SEGMENTS.len()];
            for &i in f {
                let row = authored[i as usize];
                for (joint, weight) in row.joints.into_iter().zip(row.weights) {
                    share[usize::from(joints[usize::from(joint)])] += weight;
                }
            }
            let dominant = share[usize::from(segment)];
            assert!(share.iter().all(|&w| w <= dominant + 1e-12));
            let side = usize::from(b.points[f[0] as usize][0] < 0.);
            seen[side] += 1;
        }
        assert!(seen.iter().all(|&count| count > 0));
    }

    #[test]
    fn a_box_and_a_sphere_match_their_closed_forms() {
        // An offset 0.2 by 0.3 by 0.5 box.
        let (size, at) = ([0.2, 0.3, 0.5], [1.4, -0.7, 2.1]);
        let corners: Vec<Point> = (0..8)
            .map(|i| [0, 1, 2].map(|k| at[k] + size[k] * (f64::from((i >> k & 1) as u8) - 0.5)))
            .collect();
        let faces = [
            [0, 2, 1],
            [1, 2, 3],
            [4, 5, 6],
            [5, 7, 6],
            [0, 1, 4],
            [1, 5, 4],
            [2, 6, 3],
            [3, 6, 7],
            [0, 4, 2],
            [2, 4, 6],
            [1, 3, 5],
            [3, 7, 5],
        ];
        let m = solid(&corners, &faces);
        assert!((m.volume - 0.03).abs() < 1e-15);
        assert!(dist(m.centre(), at) < 1e-13);
        let mass = 12.;
        let got = m.inertia(mass);
        for i in 0..3 {
            for (j, &value) in got[i].iter().enumerate() {
                let (a, b) = (size[(i + 1) % 3], size[(i + 2) % 3]);
                let want = if i == j {
                    mass / 12. * (a * a + b * b)
                } else {
                    0.
                };
                assert!((value - want).abs() < 1e-11, "{i} {j} {value}");
            }
        }
        // A sphere converges to 4/3 πr³ and 2/5 mr² with the square of the spacing.
        let sphere = |n: usize| {
            let (r, at) = (0.1, [0.5, 0.2, 0.9]);
            let p = |i: usize, j: usize| {
                let (a, b) = (
                    std::f64::consts::PI * i as f64 / n as f64,
                    std::f64::consts::PI * j as f64 / n as f64,
                );
                add(at, mul([a.sin() * b.cos(), a.sin() * b.sin(), a.cos()], r))
            };
            let mut m = Moments::default();
            for i in 0..n {
                for j in 0..2 * n {
                    m.triangle(p(i, j), p(i + 1, j), p(i + 1, j + 1));
                    m.triangle(p(i, j), p(i + 1, j + 1), p(i, j + 1));
                }
            }
            assert!(dist(m.centre(), at) < 1e-9);
            let volume = 4. / 3. * std::f64::consts::PI * r * r * r;
            (
                (m.volume / volume - 1.).abs(),
                (m.inertia(3.)[1][1] / (0.4 * 3. * r * r) - 1.).abs(),
            )
        };
        let (coarse, fine) = (sphere(40), sphere(80));
        assert!(fine.0 < 2e-3 && fine.1 < 3e-3, "{fine:?}");
        assert!((coarse.0 / fine.0 - 4.).abs() < 0.1 && (coarse.1 / fine.1 - 4.).abs() < 0.1);
    }

    #[test]
    fn segments_close_and_conserve_the_whole_body() {
        for desc in [
            EXAMPLE_ADULT,
            EXAMPLE_CHILD,
            "26y woman 165cm 60kg",
            "8y boy 128cm 26kg",
        ] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let m = b.mass_model().unwrap();
            assert_eq!(m.segments.len(), 15);
            assert!(m.closure_kg.abs() < 1e-10, "{}", m.closure_kg);
            assert!((m.density_kg_m3 - 980.).abs() < 1e-6);
            let com = mul(
                m.segments
                    .iter()
                    .fold([0.; 3], |s, p| add(s, mul(p.com_m, p.mass_kg))),
                1. / m.mass_kg,
            );
            assert!(dist(com, m.com_m) < 1e-12);
            // The parallel axis theorem rebuilds the whole tensor from the pieces.
            let sum = m.segments.iter().fold([[0.; 3]; 3], |s, p| {
                plus(
                    s,
                    plus(p.inertia_kg_m2, offset(p.mass_kg, sub(p.com_m, com))),
                )
            });
            for i in 0..3 {
                for j in 0..3 {
                    assert!((sum[i][j] - m.inertia_kg_m2[i][j]).abs() < 1e-9);
                }
            }
            for s in &m.segments {
                let [a, b, c] = s.principal_moments_kg_m2;
                // Any real solid satisfies the triangle inequality on its moments.
                assert!(a > 0. && a <= b && b <= c && a + b > c, "{}", s.name);
            }
            for (l, r) in [(3, 6), (4, 7), (5, 8), (9, 12), (10, 13), (11, 14)] {
                let (l, r) = (&m.segments[l], &m.segments[r]);
                assert_eq!(l.name, r.name);
                assert!((l.mass_kg / r.mass_kg - 1.).abs() < 0.02, "{}", l.name);
            }
        }
    }

    #[test]
    fn every_piece_is_a_closed_surface() {
        let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let cuts = partition().unwrap();
        let here = pieces(b.vertices(), b.triangles(), cuts);
        let moved: Vec<Point> = b
            .vertices()
            .iter()
            .map(|&v| add(v, [3., -4., 5.]))
            .collect();
        // An open surface would change its signed volume when the origin moves.
        for (a, b) in here.iter().zip(&pieces(&moved, b.triangles(), cuts)) {
            assert!((a.volume - b.volume).abs() < 1e-11);
            assert!(dist(add(a.centre(), [3., -4., 5.]), b.centre()) < 1e-9);
        }
        // Damage one label and the cut no longer closes into pairs of matching edges.
        let mut labels = cuts.faces.clone();
        let k = labels.iter().position(|&l| l == 2).unwrap();
        labels[k] = 5;
        let bad = close(b.triangles(), &labels);
        assert!(bad.is_err() || bad.unwrap().len() > cuts.caps.len());
        let mut open = b.triangles().to_vec();
        open.pop();
        assert!(close(&open, &cuts.faces[..open.len()]).is_err());
    }

    #[test]
    fn subdividing_a_segment_conserves_its_moments() {
        let b = Body::fit(&parse(EXAMPLE_CHILD).unwrap()).unwrap();
        let cuts = partition().unwrap();
        let whole = pieces(b.vertices(), b.triangles(), cuts);
        // Split the left shank across its middle joint and give the far half a spare label.
        let middle = b.joints[5].head_m[2];
        let labels: Vec<u8> = b
            .triangles()
            .iter()
            .zip(&cuts.faces)
            .map(|(f, &l)| {
                let z = f.iter().map(|&i| b.vertices()[i as usize][2]).sum::<f64>() / 3.;
                if l == 10 && z < middle { 15 } else { l }
            })
            .collect();
        let caps = close(b.triangles(), &labels).unwrap();
        assert_eq!(caps.len(), cuts.caps.len() + 1);
        let (mut upper, mut lower) = (Moments::default(), Moments::default());
        for (f, &l) in b.triangles().iter().zip(&labels) {
            let [p, q, r] = f.map(|i| b.vertices()[i as usize]);
            match l {
                10 => upper.triangle(p, q, r),
                15 => lower.triangle(p, q, r),
                _ => {}
            }
        }
        for cap in &caps {
            let centre = mul(
                cap.ring
                    .iter()
                    .fold([0.; 3], |s, &i| add(s, b.vertices()[i as usize])),
                1. / cap.ring.len() as f64,
            );
            for e in &cap.edges {
                let [p, q] = e.map(|i| b.vertices()[i as usize]);
                for (side, (p, q)) in cap.sides.into_iter().zip([(q, p), (p, q)]) {
                    match side {
                        10 => upper.triangle(p, q, centre),
                        15 => lower.triangle(p, q, centre),
                        _ => {}
                    }
                }
            }
        }
        assert!(upper.volume > 0. && lower.volume > 0.);
        assert!((upper.volume + lower.volume - whole[10].volume).abs() < 1e-14);
        assert!(dist(add(upper.first, lower.first), whole[10].first) < 1e-14);
        // Second moments decide the inertia, so they must add up as well.
        for i in 0..3 {
            for j in 0..3 {
                let sum = upper.second[i][j] + lower.second[i][j];
                let size = whole[10].second[2][2];
                assert!(
                    (sum - whole[10].second[i][j]).abs() < 1e-12 * size,
                    "{i} {j}"
                );
                assert!(i != j || upper.second[i][j] < 0.99 * whole[10].second[i][j]);
            }
        }
    }

    #[test]
    fn supplied_masses_leave_a_positive_remainder() {
        let b = Body::fit(&parse("30y man 180cm 80kg").unwrap()).unwrap();
        let known = |list: &[(&str, f64)]| {
            let map = list.iter().map(|&(k, v)| (k.to_string(), v)).collect();
            b.mass_model_with(&map)
        };
        let plain = b.mass_model().unwrap();
        let light = known(&[("left.shank", 2.), ("left.foot", 0.8)]).unwrap();
        assert!((light.segments[10].mass_kg - 2.).abs() < 1e-12);
        assert!(light.closure_kg.abs() < 1e-10);
        assert!(light.density_kg_m3 > plain.density_kg_m3);
        // The mass taken off the lower leg moves to the centre of everything else.
        let own = |i: usize| (&plain.segments[i], light.segments[i].mass_kg);
        let (mut shift, mut taken, mut lower) = ([0.; 3], 0., 0.);
        for (s, now) in [own(10), own(11)] {
            shift = sub(shift, mul(s.com_m, s.mass_kg - now));
            taken += s.mass_kg - now;
            lower += s.mass_kg;
        }
        let rest = plain.segments.iter().enumerate();
        let rest = rest.filter(|(i, _)| ![10, 11].contains(i));
        let rest = rest.fold([0.; 3], |a, (_, s)| add(a, mul(s.com_m, s.mass_kg)));
        shift = add(shift, mul(rest, taken / (80. - lower)));
        let want = add(plain.com_m, mul(shift, 1. / 80.));
        assert!(dist(light.com_m, want) < 1e-12);
        assert!(light.com_m[0] < plain.com_m[0] && light.com_m[2] > plain.com_m[2]);
        // Naming the masses the model already had changes nothing.
        let same: Vec<(String, f64)> = plain
            .segments
            .iter()
            .map(|s| (s.key(), s.mass_kg))
            .collect();
        for n in [3, 15] {
            let m = b
                .mass_model_with(&same[..n].iter().cloned().collect())
                .unwrap();
            assert!(dist(m.com_m, plain.com_m) < 1e-12);
            for i in 0..3 {
                assert!((m.inertia_kg_m2[i][i] - plain.inertia_kg_m2[i][i]).abs() < 1e-9);
            }
        }
        for bad in [
            vec![("torso", 79.9), ("head", 0.2)],
            vec![("torso", 80.)],
            vec![("torso", -1.)],
            vec![("torso", 0.)],
            vec![("torso", f64::NAN)],
        ] {
            assert_eq!(known(&bad).unwrap_err().code, "invalid_mass", "{bad:?}");
        }
        assert_eq!(known(&[("thigh", 9.)]).unwrap_err().code, "unknown_segment");
        let mut heavy = same.clone();
        heavy[0].1 += 1.;
        assert!(b.mass_model_with(&heavy.into_iter().collect()).is_err());
    }

    #[test]
    fn adults_list_published_fractions_for_the_whole_body() {
        for text in ["24y man 174cm 73kg", "19y woman 173cm 62kg"] {
            let b = Body::fit(&parse(text).unwrap()).unwrap();
            let m = b.mass_model().unwrap();
            // Head and trunk count once and every limb part twice.
            let whole = |f: fn(&PublishedFraction) -> f64| -> f64 {
                let once: f64 = m.published[..2].iter().map(f).sum();
                once + 2. * m.published[2..].iter().map(f).sum::<f64>()
            };
            assert!((whole(|p| p.published) - 1.).abs() < 2e-4);
            // Left and right differ by less than two percent of a limb.
            assert!((whole(|p| p.mass_fraction) - 1.).abs() < 5e-3);
        }
        let child = Body::fit(&parse(EXAMPLE_CHILD).unwrap()).unwrap();
        assert!(child.mass_model().unwrap().published.is_empty());
    }

    #[test]
    fn longer_legs_move_mass_down_at_the_same_weight() {
        let fit = |legs: &str| {
            let b = Body::fit(&parse(&format!("30y man 180cm 80kg {legs} legs")).unwrap()).unwrap();
            b.mass_model().unwrap()
        };
        let (short, long) = (fit("short"), fit("long"));
        assert_eq!(short.mass_kg, long.mass_kg);
        let thigh = |m: &MassModel| -m.segments[9].com_from_joint_m[2];
        assert!(thigh(&long) > thigh(&short) + 0.005);
        assert!(long.segments[10].inertia_kg_m2[0][0] > short.segments[10].inertia_kg_m2[0][0]);
    }

    #[test]
    fn outlines_and_margins() {
        let square = hull(vec![
            [0., 0.],
            [1., 1.],
            [1., 0.],
            [0.5, 0.5],
            [0., 1.],
            [0.5, 0.],
            [1., 1.],
        ]);
        assert_eq!(square, [[0., 0.], [1., 0.], [1., 1.], [0., 1.]]);
        assert_eq!(area(&square), 1.);
        assert_eq!(margin(&square, [0.5, 0.4]), Some(0.4));
        assert_eq!(margin(&square, [1.25, 0.5]), Some(-0.25));
        assert_eq!(margin(&square, [4., 5.]), Some(-5.));
        assert_eq!(margin(&[], [0., 0.]), None);
        assert!(margin(&hull(vec![[0., 0.], [1., 0.]]), [0.5, 0.]).unwrap() <= 0.);
    }

    #[test]
    fn standing_balances_and_a_seat_does_not() {
        for desc in [EXAMPLE_ADULT, EXAMPLE_CHILD, "26y woman 165cm 60kg"] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let at = |pose: &Pose| b.balance(&b.pose(pose).unwrap()).unwrap();
            let stand = at(&Pose::preset("stand").unwrap());
            assert!(
                stand.balanced && stand.margin_m.unwrap() > 0.02,
                "{stand:?}"
            );
            assert!(stand.ground_penetration_m < 0.002);
            // Without its chair a seated body would fall backward.
            let seated = at(&Pose::preset("seated").unwrap());
            assert!(!seated.balanced && seated.margin_m.unwrap() < -0.05);
            let mut lean = Pose::preset("stand").unwrap();
            lean.support = crate::Support::Free;
            lean.translation_m = [0., 0., 0.4];
            let floating = at(&lean);
            assert!(floating.margin_m.is_none() && !floating.balanced);
            // Bent knees with planted ankles put the shins through the floor. The outline of
            // that skin surrounds the centre of mass, and still nothing holds the body up.
            let mut kneel = Pose::preset("stand").unwrap();
            kneel.edit("knee=90").unwrap();
            let sunk = at(&kneel);
            assert!(sunk.margin_m.unwrap() > 0. && !sunk.balanced, "{sunk:?}");
            assert!(sunk.ground_penetration_m > 0.05 * b.report().height_m);
            let frame = b.pose(&kneel).unwrap();
            assert_eq!(
                b.ground_penetration_m(&frame).unwrap(),
                sunk.ground_penetration_m
            );
            for pose in POSES {
                let r = at(&Pose::preset(pose).unwrap());
                assert!(
                    r.rigid_model_gap_mm < 0.012 * b.report().height_m * 1000.,
                    "{pose} {r:?}"
                );
            }
        }
    }
}
