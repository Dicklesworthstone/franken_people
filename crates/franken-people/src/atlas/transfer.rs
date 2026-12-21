//! Landmark transfer for visual inspection. Source points in this file are
//! millimetres in the BodyParts3D reference, external APIs always use metres.
//! Long structures use a local orthonormal frame. Soft structures can span
//! adjacent frames. Never use a fitted mesh as a constitutive tissue model.
use super::{Element, Mesh};
use crate::{Body, Frame, Point, Result, Side, math::*};
use serde::Serialize;

pub const METHOD: &str = "frankenpeople.atlas.landmarks/1";

#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Binding {
    pub rest_m: Point,
    pub joints: [u8; 4],
    pub weights: [f64; 4],
}
impl Binding {
    fn rigid(rest_m: Point, j: usize) -> Self {
        Self {
            rest_m,
            joints: [j as u8, 0, 0, 0],
            weights: [1., 0., 0., 0.],
        }
    }
    fn blend(a: Self, b: Self, t: f64) -> Self {
        if t <= 0. {
            return a;
        }
        if t >= 1. {
            return b;
        }
        let mut out = Self::rigid(mix(a.rest_m, b.rest_m, t), 0);
        out.weights = [0.; 4];
        let mut occupied = 0;
        for (m, f) in [(a, 1. - t), (b, t)] {
            for (j, w) in m.joints.into_iter().zip(m.weights) {
                if w <= 0. {
                    continue;
                }
                let i = out.joints[..occupied]
                    .iter()
                    .position(|&x| x == j)
                    .unwrap_or_else(|| {
                        let i = occupied;
                        if i < 4 {
                            out.joints[i] = j;
                            occupied += 1;
                        }
                        i
                    });
                if i < 4 {
                    out.weights[i] += f * w;
                }
            }
        }
        let total = out.weights.iter().sum::<f64>();
        out.weights = out.weights.map(|w| w / total);
        out
    }
    pub(crate) fn at(&self, b: &Body, f: &Frame) -> Point {
        let mut p = [0.; 3];
        for (&j, &w) in self.joints.iter().zip(&self.weights) {
            if w > 0. {
                p = add(p, mul(f.transform(b, j as usize, self.rest_m), w));
            }
        }
        p
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct RegistrationReport {
    pub method: &'static str,
    pub body_id: String,
    pub qualification: &'static str,
    pub calibrated: bool,
    pub source_hip_spacing_m: f64,
    pub target_hip_spacing_m: f64,
    pub longitudinal_scales: Vec<(String, f64)>,
    pub transfer_note: &'static str,
}

#[derive(Clone)]
struct Segment {
    origin: Point,
    src: [Point; 3],
    dest: Point,
    dst: [Point; 3],
    joint: usize,
    scale: f64,
}
fn triad(from: Point, to: Point, across: Point) -> [Point; 3] {
    let z = unit(sub(to, from));
    let y = unit(cross(z, across));
    [cross(y, z), y, z]
}
impl Segment {
    fn new(
        joint: usize,
        [a, b]: [Point; 2],
        [c, d]: [Point; 2],
        source: Point,
        target: Point,
        radial: f64,
    ) -> Self {
        let src = triad(a, b, source);
        let scale = dist(c, d) / dist(a, b);
        let [x, y, z] = triad(c, d, target);
        Self {
            origin: a,
            src,
            dest: c,
            dst: [mul(x, radial), mul(y, radial), mul(z, scale)],
            joint,
            scale,
        }
    }
    fn map(&self, p: Point) -> Binding {
        let mut v = self.dest;
        for i in 0..3 {
            v = add(v, mul(self.dst[i], dot(sub(p, self.origin), self.src[i])));
        }
        Binding::rigid(v, self.joint)
    }
}
fn s(t: f64) -> f64 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn contact(a: &Segment, b: &Segment, p: Point, z: f64, half: f64) -> Binding {
    Binding::blend(a.map(p), b.map(p), s(0.5 + (z - p[2]) / (2. * half)))
}
const X: Point = [1., 0., 0.];
const Z: Point = [0., 0., 1.];

// Reference digit roots, knuckles and tips, including a thumb metacarpal.
const FINGERS: [[Point; 4]; 5] = [
    [
        [279., -127., 790.],
        [306., -148., 762.],
        [315., -160., 739.],
        [322., -172., 720.],
    ],
    [
        [288., -139., 723.],
        [299., -154., 689.],
        [304., -172., 673.],
        [307., -186., 663.],
    ],
    [
        [266., -139., 722.],
        [273., -160., 686.],
        [275., -179., 664.],
        [276., -194., 654.],
    ],
    [
        [245., -139., 727.],
        [248., -159., 692.],
        [249., -179., 672.],
        [249., -193., 665.],
    ],
    [
        [229., -139., 735.],
        [224., -157., 705.],
        [223., -170., 688.],
        [223., -182., 677.],
    ],
];
const TOES: [Point; 5] = [
    [92., -189., -52.],
    [116., -184., -56.],
    [130., -177., -56.],
    [141., -168., -58.],
    [152., -154., -59.],
];
struct Limb {
    thigh: Segment,
    calf: Segment,
    foot: Segment,
    arm: Segment,
    forearm: Segment,
    palm: Segment,
    fingers: Vec<Segment>,
    metacarpals: Vec<Segment>,
    toes: Vec<Segment>,
}

impl Limb {
    fn new(b: &Body, side: Side, r: f64) -> Self {
        let sign = side.sign();
        let mirror = |[x, y, z]: Point| [sign * x, y, z];
        let leg = if side == Side::Left { 2 } else { 22 };
        let arm = if side == Side::Left { 50 } else { 76 };
        let j = |i: usize| b.joints[i].head_m;
        let end = |i: usize| b.joints[i].tail_m;
        let build =
            |i, a, d, tip, rad| Segment::new(i, [mirror(a), mirror(d)], [j(i), tip], X, X, rad);
        let thigh = build(
            leg,
            [83.84, -79.28, 809.72],
            [76., -80., 382.],
            j(leg + 2),
            r,
        );
        let calf = build(leg + 2, [76., -80., 382.], [72., -74., -1.], j(leg + 4), r);
        let foot = Segment::new(
            leg + 4,
            [mirror([72., -74., -1.]), mirror(TOES[1])],
            [j(leg + 4), j(leg + 7)],
            Z,
            Z,
            r,
        );
        let upper = build(
            arm,
            [162.74, -76.33, 1315.95],
            [213., -72., 1041.],
            j(arm + 2),
            r,
        );
        let forearm = build(
            arm + 2,
            [213., -72., 1041.],
            [253., -116., 807.],
            j(arm + 4),
            r,
        );
        let knuckle = |f: usize| arm + 5 + 4 * f;
        let width = dist(j(knuckle(1)), j(knuckle(4))) / dist(FINGERS[1][0], FINGERS[4][0]);
        let across = sub(j(knuckle(1)), j(knuckle(4)));
        let palm = Segment::new(
            arm + 4,
            [mirror([253., -116., 807.]), mirror(FINGERS[2][0])],
            [j(arm + 4), j(knuckle(2))],
            mirror(X),
            across,
            width,
        );
        let metacarpals = [
            [265., -125., 783.],
            [260., -122., 782.],
            [250., -123., 781.],
            [239., -127., 783.],
        ]
        .iter()
        .enumerate()
        .map(|(k, &a)| {
            let joint = knuckle(k + 1);
            let target = mix(j(joint - 1), j(joint), 0.12);
            Segment::new(
                joint - 1,
                [mirror(a), mirror(FINGERS[k + 1][0])],
                [target, j(joint)],
                mirror(X),
                across,
                width * 0.86,
            )
        })
        .collect();
        let mut fingers = Vec::new();
        for (digit, points) in FINGERS.iter().enumerate() {
            for k in 0..3 {
                let i = knuckle(digit) + k;
                let next = if k == 2 {
                    mix(j(i), end(i), 0.83)
                } else {
                    j(i + 1)
                };
                fingers.push(Segment::new(
                    i,
                    [mirror(points[k]), mirror(points[k + 1])],
                    [j(i), next],
                    mirror(X),
                    across,
                    width * 0.81,
                ));
            }
        }
        let toes = TOES
            .iter()
            .enumerate()
            .map(|(digit, &root)| {
                let i = leg + [5, 7, 10, 13, 16][digit];
                let last = if digit == 0 { i + 1 } else { i + 2 };
                // The animation tails can extend beyond a toe's skin. Locate
                // each tip in the fitted toe surface, retaining a distal pad.
                let points = b
                    .vertices()
                    .iter()
                    .zip(b.skin())
                    .filter_map(|(&p, w)| (i..=last).contains(&(w.joints[0] as usize)).then_some(p))
                    .collect::<Vec<_>>();
                let tip = [
                    [116., -235., -65.],
                    [139., -234., -66.],
                    [151., -223., -67.],
                    [160., -206., -68.],
                    [166., -186., -68.],
                ][digit];
                let (start, stop, radial) = if points.is_empty() {
                    (j(i), end(last), r)
                } else {
                    let [lo, hi] = bounds(&points);
                    let depth = hi[1] - lo[1];
                    let mid = mix(lo, hi, 0.5);
                    let x = 0.6 * mid[0] + 0.4 * j(last)[0];
                    let width = [36., 18., 18., 18., 18.][digit];
                    let size = ((hi[0] - lo[0]) / width).clamp(0.5 * r, 1.1 * r);
                    (
                        [j(i)[0], j(i)[1], mid[2] + 0.15 * (hi[2] - lo[2])],
                        [x, lo[1] + 0.13 * depth, mid[2]],
                        size * 0.86,
                    )
                };
                Segment::new(i, [mirror(root), mirror(tip)], [start, stop], Z, Z, radial)
            })
            .collect();
        Self {
            thigh,
            calf,
            foot,
            arm: upper,
            forearm,
            palm,
            fingers,
            metacarpals,
            toes,
        }
    }

    fn explicit(&self, n: &str) -> Option<&Segment> {
        if n.ends_with(" femur") {
            return Some(&self.thigh);
        }
        if n.ends_with(" tibia") || n.ends_with(" fibula") || n.ends_with(" patella") {
            return Some(&self.calf);
        }
        if n.ends_with(" humerus") {
            return Some(&self.arm);
        }
        if n.ends_with(" ulna") || n.ends_with(" radius") {
            return Some(&self.forearm);
        }
        if n.contains("metacarpal bone") {
            if n.contains("first ") {
                return Some(&self.fingers[0]);
            }
            for (i, digit) in ["second ", "third ", "fourth ", "fifth "]
                .iter()
                .enumerate()
            {
                if n.contains(digit) {
                    return Some(&self.metacarpals[i]);
                }
            }
            return Some(&self.palm);
        }
        if n.contains("phalanx") {
            let which = if n.contains("distal phalanx") {
                2
            } else if n.contains("middle phalanx") || n.contains("thumb") {
                1
            } else {
                0
            };
            for (i, label) in [
                "thumb",
                "index finger",
                "middle finger",
                "ring finger",
                "little finger",
            ]
            .iter()
            .enumerate()
            {
                if n.contains(label) {
                    return Some(&self.fingers[i * 3 + which]);
                }
            }
            for (i, label) in [
                "big toe",
                "second toe",
                "third toe",
                "fourth toe",
                "little toe",
            ]
            .iter()
            .enumerate()
            {
                if n.contains(label) {
                    return Some(&self.toes[i]);
                }
            }
        }
        None
    }
}

#[derive(Copy, Clone)]
struct Section {
    z: f64,
    joint: usize,
    target_z: f64,
    lateral: f64,
    depth: f64,
    offset_y: f64,
}
impl Section {
    fn project(self, [x, y, _]: Point) -> Point {
        [
            self.lateral * x,
            self.offset_y + self.depth * y,
            self.target_z,
        ]
    }
}

pub struct Registration<'b> {
    body: &'b Body,
    sides: [Limb; 2],
    centers: Vec<Section>,
}
impl<'b> Registration<'b> {
    pub fn new(body: &'b Body) -> Self {
        let j = |i: usize| body.joints[i].head_m;
        let stature = body.report.height_m / 1719.4712;
        let radial = (body.report.volume_m3 / (body.report.height_m * 0.036))
            .sqrt()
            .clamp(0.56, 1.55)
            * 0.001;
        let r = 0.6 * stature + 0.4 * radial;
        let sides = [Side::Left, Side::Right].map(|side| Limb::new(body, side, r));
        let hips = mix(j(2), j(22), 0.5);
        let eyes = mix(j(143), j(148), 0.5);
        let skull = dist(j(143), j(148)) / 60.;
        let trunk = dist(j(50), j(76)) / 325.48;
        let shoulder = mix(j(50), j(76), 0.5);
        let h = body.report.height_m;
        // Independent cut-plane dimensions of the source outer mesh (FJ2810).
        // Use a central sagittal window so the hands don't define abdominal depth.
        // Each corresponding target cut comes from the actual fitted triangles.
        let slice =
            |z: f64, joint: usize, target_z: f64, [lo, hi]: [f64; 2], lateral: f64, margin: f64| {
                let fallback = body.joints[joint].head_m[1];
                let [_, front, back] =
                    crate::body::axial_extent(body.basis, body.vertices(), target_z, 0.06 * h)
                        .unwrap_or([0., fallback + lo * lateral, fallback + hi * lateral]);
                let depth =
                    (((back - front) / (hi - lo)) * margin).clamp(lateral * 0.55, lateral * 1.4);
                Section {
                    z,
                    joint,
                    target_z,
                    lateral,
                    depth,
                    offset_y: 0.5 * (back + front - depth * (lo + hi)),
                }
            };
        let pelvis = dist(j(2), j(22)) / 167.68;
        let up = |z: f64| hips[2] + (shoulder[2] - hips[2]) * (z - 809.72) / (1315.95 - 809.72);
        let mut centers = vec![
            slice(750., 0, up(750.), [-198., 15.], pelvis, 0.95),
            Section {
                z: 809.72,
                joint: 0,
                target_z: hips[2],
                lateral: pelvis,
                depth: r,
                offset_y: hips[1] + 79.28 * r,
            },
            slice(846., 41, up(846.), [-192., 40.], pelvis, 0.96),
            slice(921., 42, up(921.), [-203., 6.], 0.5 * (pelvis + r), 0.91),
            slice(987., 43, up(987.), [-209., -2.], r, 0.91),
            slice(1055., 44, up(1055.), [-218., 8.], 0.95 * trunk, 0.91),
            slice(1140., 47, up(1140.), [-221., 27.], 0.94 * trunk, 0.91),
            slice(1190., 47, up(1190.), [-226., 37.], 0.94 * trunk, 0.9),
            slice(1240., 47, up(1240.), [-215., 44.], 0.96 * trunk, 0.91),
            slice(1280., 47, up(1280.), [-194., 43.], trunk, 0.92),
            slice(1315.95, 47, shoulder[2], [-171., 37.], trunk, 0.96),
            slice(1381., 100, j(100)[2], [-128., 2.], r, 0.88),
            slice(1408., 101, j(101)[2], [-139., -13.], r, 0.83),
            slice(1450., 102, j(102)[2], [-188., -16.], skull, 0.9),
            slice(1475., 103, j(103)[2], [-192., -9.], skull, 0.88),
            slice(1518., 103, eyes[2], [-190., 17.], skull, 0.89),
            slice(
                1570.,
                103,
                eyes[2] + (h - eyes[2]) * 0.42,
                [-181., 22.],
                skull,
                0.91,
            ),
        ];
        let top = centers[centers.len() - 1];
        centers.push(Section {
            z: 1641.36,
            target_z: h - 0.006 * h,
            ..top
        });
        Self {
            body,
            sides,
            centers,
        }
    }

    pub fn report(&self) -> RegistrationReport {
        let mut scales = Vec::new();
        for (name, limb) in ["left", "right"].into_iter().zip(&self.sides) {
            for (label, seg) in [
                ("thigh", &limb.thigh),
                ("calf", &limb.calf),
                ("foot", &limb.foot),
                ("arm", &limb.arm),
                ("forearm", &limb.forearm),
                ("palm", &limb.palm),
            ] {
                scales.push((format!("{name}.{label}"), seg.scale * 1000.));
            }
        }
        RegistrationReport {
            method: METHOD,
            body_id: self.body.person.id.clone(),
            qualification: if self.body.person.request.age_years < 18. {
                "unvalidated pediatric transfer from an adult reference"
            } else {
                "unvalidated adult transfer"
            },
            calibrated: false,
            source_hip_spacing_m: 0.16768,
            target_hip_spacing_m: dist(self.body.joints[2].head_m, self.body.joints[22].head_m),
            longitudinal_scales: scales,
            transfer_note: "Geometric registration only. Tissue volumes, contact, deformation, developmental stage and individual anatomy are unverified.",
        }
    }
    fn axial(&self, p: Point) -> Binding {
        let z = p[2];
        let i = self
            .centers
            .partition_point(|c| c.z < z)
            .clamp(1, self.centers.len() - 1);
        let (a, b) = (self.centers[i - 1], self.centers[i]);
        let t = (z - a.z) / (b.z - a.z);
        let mut center = mix(a.project(p), b.project(p), t.clamp(0., 1.));
        center[2] = a.target_z + t * (b.target_z - a.target_z);
        Binding::blend(
            Binding::rigid(center, a.joint),
            Binding::rigid(center, b.joint),
            s(t),
        )
    }
    fn map(&self, p: Point) -> Binding {
        let [x, _, z] = p;
        let x = x.abs();
        let limb = &self.sides[usize::from(p[0] < 0.)];
        if (580.0..1360.).contains(&z) {
            let edge = if z > 1000. {
                168. - 0.115 * (z - 1030.)
            } else {
                180. + 0.11 * (1000. - z)
            };
            let blend = s((x - edge + 23.) / 46.) * s((1360. - z) / 70.);
            if blend > 0. {
                let arm = if z > 930. {
                    contact(&limb.arm, &limb.forearm, p, 1041., 54.)
                } else {
                    contact(&limb.forearm, &limb.palm, p, 807., 32.)
                };
                if blend >= 1. {
                    return arm;
                }
                return Binding::blend(self.lower(p, limb), arm, blend);
            }
        }
        self.lower(p, limb)
    }
    fn lower(&self, p: Point, limb: &Limb) -> Binding {
        let z = p[2];
        if z >= 856. {
            return self.axial(p);
        }
        let lower = if z > 200. {
            contact(&limb.thigh, &limb.calf, p, 382., 56.)
        } else {
            contact(&limb.calf, &limb.foot, p, 0., 42.)
        };
        let t = s((z - 710.) / 146.);
        if t == 0. {
            return lower;
        }
        Binding::blend(lower, self.axial(p), t)
    }

    pub fn bind(&self, part: &Element, mesh: &Mesh) -> Vec<Binding> {
        let n = part.name.to_lowercase();
        let side = usize::from(part.laterality() == Some("right"));
        let limb = &self.sides[side];
        let rigid = matches!(part.layer.as_str(), "bone" | "tooth");
        let bounds = mesh.bounds_m();
        let center = mul(mix(bounds[0], bounds[1], 0.5), 1000.);
        let segment = if rigid { limb.explicit(&n) } else { None };
        let fixed = if !rigid || segment.is_some() {
            None
        } else if n.contains("mandible") || n.contains("lower ") && part.layer == "tooth" {
            Some(104)
        } else if n.contains("hip bone") || n.contains("sacrum") || n.contains("coccyx") {
            Some(0)
        } else if n.contains("clavicle") {
            Some(48 + side * 26)
        } else if n.contains("scapula") {
            Some(49 + side * 26)
        } else if center[2] > 1410. && !n.contains("vertebra") {
            Some(103)
        } else {
            let p = self.map(center);
            Some(
                p.joints[(0..4)
                    .max_by(|&i, &j| p.weights[i].total_cmp(&p.weights[j]))
                    .unwrap_or(0)] as usize,
            )
        };
        mesh.vertices
            .iter()
            .map(|&q| {
                let p = mul(q, 1000.);
                if let Some(seg) = segment {
                    return seg.map(p);
                }
                let m = if rigid && matches!(fixed, Some(0 | 41..=49 | 74 | 75 | 100..=104)) {
                    self.axial(p)
                } else {
                    self.map(p)
                };
                if let Some(j) = fixed {
                    Binding::rigid(m.rest_m, j)
                } else {
                    m
                }
            })
            .collect()
    }

    pub fn pose(&self, bindings: &[Binding], f: &Frame) -> Result<Vec<Point>> {
        f.check(self.body)?;
        if bindings.iter().any(|b| {
            b.joints.iter().any(|&j| j as usize >= crate::JOINTS)
                || b.rest_m.iter().chain(&b.weights).any(|x| !x.is_finite())
        }) {
            return Err(super::bad());
        }
        Ok(bindings.iter().map(|b| b.at(self.body, f)).collect())
    }
}
