//! A bent trunk turns a little at every disc. The rig has 11 joints from the pelvis to the skull, a
//! spine has 24, so blocks of two or three vertebrae used to tip against each other as one piece.
//! Here every rig joint hands its turn on to the discs around it. The shares follow from the
//! distances alone. They are not measured ranges of motion. A rib turns about its head on the
//! vertebra, so that its front end stays with the breastbone, and its cartilage joins the two.
use super::{Element, limb::Carrier};
use crate::{
    Body, Frame, Point,
    math::{Q, add, arc, compose, dist, dot, length, mul, rot, sub, unit},
    rig::inverse,
};
use std::sync::Arc;

/// Joints of the rig from the lowest lumbar disc to the head. The head turns about a point between axis
/// and atlas, 27 mm below the joint that a real skull nods in. So the atlas goes with the skull here.
const RIG: [usize; 11] = [41, 42, 43, 44, 45, 46, 47, 100, 101, 102, HEAD];
const HEAD: usize = 103;
/// The joint whose place in the fitted body holds for all of the neck.
const NECK: usize = 102;
/// The joint of the rig that carries the breastbone.
const BREASTBONE: usize = 46;
const LEVELS: usize = 24;
/// How far behind the middle of its disc a vertebra tips, in metres: lumbar, thoracic, cervical.
/// Chosen by eye. The joints of the rig lie further back still. Tipping about the middle would
/// leave the column 16 mm too long for a trunk that bends as far as it can.
const BEHIND: [f64; 3] = [0.008, 0.004, 0.002];
/// Middle of the joint below each vertebra from L5 to the atlas: depth and height on the drawn body
/// in metres. `column()` in tools/sculpt/spine.py puts the discs there.
const BELOW: [[f64; 2]; LEVELS] = [
    [0.0200, 1.0433],
    [0.0073, 1.0789],
    [0.0008, 1.1169],
    [0.0043, 1.1540],
    [0.0155, 1.1878],
    [0.0258, 1.2203],
    [0.0335, 1.2493],
    [0.0407, 1.2777],
    [0.0459, 1.3058],
    [0.0498, 1.3325],
    [0.0521, 1.3581],
    [0.0526, 1.3828],
    [0.0512, 1.4072],
    [0.0481, 1.4298],
    [0.0436, 1.4515],
    [0.0375, 1.4730],
    [0.0301, 1.4933],
    [0.0230, 1.5121],
    [0.0173, 1.5307],
    [0.0141, 1.5477],
    [0.0124, 1.5649],
    [0.0120, 1.5825],
    [0.0122, 1.6004],
    [0.0124, 1.6300],
];
/// Head and front end of the left ribs 1 to 10 and the far end of their cartilage on the drawn body
/// in metres, from tools/sculpt/axial.py.
const CAGE: [[Point; 3]; 10] = [
    [
        [0.0198, 0.0311, 1.5076],
        [0.0531, -0.0509, 1.4386],
        [0.0270, -0.0760, 1.4410],
    ],
    [
        [0.0182, 0.0372, 1.4929],
        [0.0637, -0.0663, 1.4006],
        [0.0210, -0.0860, 1.4260],
    ],
    [
        [0.0170, 0.0454, 1.4723],
        [0.0796, -0.0696, 1.3646],
        [0.0140, -0.0940, 1.4020],
    ],
    [
        [0.0170, 0.0516, 1.4503],
        [0.0915, -0.0707, 1.3316],
        [0.0160, -0.0980, 1.3780],
    ],
    [
        [0.0172, 0.0564, 1.4279],
        [0.1033, -0.0687, 1.2966],
        [0.0160, -0.0990, 1.3540],
    ],
    [
        [0.0178, 0.0599, 1.4041],
        [0.1118, -0.0663, 1.2616],
        [0.0182, -0.1010, 1.3300],
    ],
    [
        [0.0185, 0.0615, 1.3793],
        [0.1207, -0.0597, 1.2256],
        [0.0170, -0.1000, 1.3060],
    ],
    [
        [0.0193, 0.0608, 1.3538],
        [0.1221, -0.0567, 1.1926],
        [0.0617, -0.0944, 1.2487],
    ],
    [
        [0.0199, 0.0588, 1.3277],
        [0.1210, -0.0541, 1.1666],
        [0.0829, -0.0837, 1.1958],
    ],
    [
        [0.0209, 0.0538, 1.2944],
        [0.1233, -0.0427, 1.1426],
        [0.0987, -0.0726, 1.1605],
    ],
];

/// A turn and the shift after it.
type Motion = (Q, Point);

fn moved((turn, shift): Motion, p: Point) -> Point {
    add(rot(turn, p), shift)
}

/// The motion of a joint of the rig whose head lies at `head` at rest.
fn joint(frame: &Frame, j: usize, head: Point) -> Motion {
    let turn = frame.world[j];
    (turn, sub(frame.heads[j], rot(turn, head)))
}

/// Where a rib from `head` meets its cartilage, so that the cartilage still ends at `end`: the point at
/// both lengths from those two that lies nearest to `goal`.
fn meet([head, end, goal]: [Point; 3], [rib, cartilage]: [f64; 2]) -> Point {
    let line = sub(end, head);
    let d = length(line);
    let along = mul(line, 1. / d);
    let x = ((rib * rib - cartilage * cartilage + d * d) / (2. * d)).clamp(-rib, rib);
    let side = sub(goal, head);
    let side = unit(sub(side, mul(along, dot(side, along))));
    let out = (rib * rib - x * x).max(0.).sqrt();
    add(head, add(mul(along, x), mul(side, out)))
}

/// A part in the turn `turn` whose point `hold` goes to `at`, turned about it until its point `far`
/// lies towards `goal`.
fn towards(turn: Q, [hold, far]: [Point; 2], at: Point, goal: Point) -> Motion {
    let turn = compose(arc(rot(turn, sub(far, hold)), sub(goal, at)), turn);
    (turn, sub(at, rot(turn, hold)))
}

#[derive(Debug)]
pub(super) struct Column {
    /// Where the joint below each vertebra lies in the fitted body at rest.
    pivots: [Point; LEVELS],
    /// Share of the turn of each rig joint that each disc takes.
    shares: [[f64; RIG.len()]; LEVELS],
    /// Rest heads of the pelvis, the joint of the head and the joint of the breastbone.
    heads: [Point; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// A vertebra, or a rib that ends free.
    Bone,
    /// The disc below a vertebra. It turns half as far.
    Disc,
    Rib,
    Cartilage,
}

/// Where a part belongs. Levels count from L5.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Site {
    level: usize,
    kind: Kind,
    right: bool,
}

#[derive(Debug)]
pub(super) struct Level {
    column: Arc<Column>,
    site: Site,
    /// Head, front end and far end of the cartilage of this rib in the fitted body at rest.
    rib: [Point; 3],
}

pub(super) fn site(part: &Element) -> Option<Site> {
    let id = part.id.as_str();
    let right = id.ends_with("_R");
    for (prefix, kind) in [("RIB_", Kind::Rib), ("CARTILAGE_", Kind::Cartilage)] {
        if let Some(rest) = id.strip_prefix(prefix) {
            let rib: usize = rest.split_once('_')?.0.parse().ok()?;
            return (1..=12).contains(&rib).then(|| Site {
                level: 17 - rib,
                kind: if rib > CAGE.len() { Kind::Bone } else { kind },
                right,
            });
        }
    }
    let (name, kind) = (id.strip_prefix("DISC_")).map_or((id, Kind::Bone), |n| (n, Kind::Disc));
    let (top, count) = match name.chars().next()? {
        'L' => (5, 5),
        'T' => (17, 12),
        'C' => (24, 7),
        _ => return None,
    };
    let number: usize = name[1..].parse().ok()?;
    (1..=count).contains(&number).then(|| Site {
        level: top - number,
        kind,
        right,
    })
}

impl Column {
    /// `fit` maps a drawn point into the fitted body, given the joint that carries it.
    pub(super) fn new(body: &Body, fit: impl Fn(Point, u8) -> Point) -> Self {
        let drawn = RIG.map(|j| body.basis.joints[j].head_m[2]);
        let mut shares = [[0.; RIG.len()]; LEVELS];
        for (i, &at) in drawn.iter().enumerate() {
            // A joint reaches as far as the next one on either side. Only one disc lies near the
            // lowest joint, so that one reaches half as far again.
            let up = (drawn.get(i + 1)).map_or_else(|| at - drawn[i - 1], |next| next - at);
            let down = if i > 0 { at - drawn[i - 1] } else { up };
            let up = if i > 0 { up } else { 1.5 * up };
            let near = BELOW.map(|[_, z]| {
                let reach = if z > at { up } else { down };
                (1. - (z - at).abs() / reach).max(0.)
            });
            let sum: f64 = near.iter().sum();
            for (row, w) in shares.iter_mut().zip(near) {
                row[i] = w / sum;
            }
        }
        Self {
            pivots: std::array::from_fn(|level| {
                let [y, z] = BELOW[level];
                let y = y + BEHIND[usize::from(level >= 5) + usize::from(level >= 17)];
                let below = drawn.iter().rposition(|&head| head <= z);
                fit([0., y, z], below.map_or(0, |i| RIG[i].min(NECK)) as u8)
            }),
            shares,
            heads: [0, HEAD, BREASTBONE].map(|j| body.joints[j].head_m),
        }
    }

    /// The motion of every vertebra from the bind posture to a frame.
    fn motions(&self, frame: &Frame) -> [Motion; LEVELS] {
        let mut now = joint(frame, 0, self.heads[0]);
        let mut out = [now; LEVELS];
        for ((out, &pivot), row) in out.iter_mut().zip(&self.pivots).zip(&self.shares) {
            let at = moved(now, pivot);
            for (&j, &share) in RIG.iter().zip(row) {
                if share > 0. {
                    now.0 = compose(now.0, *Q::identity().slerp(&frame.local[j], share));
                }
            }
            now.1 = sub(at, rot(now.0, pivot));
            *out = now;
        }
        // Turning at other places and in smaller steps ends a little off the rig. Spread the rest
        // evenly, so that the atlas meets the skull.
        let top = self.pivots[LEVELS - 1];
        let last = joint(frame, HEAD, self.heads[1]);
        let from = moved(now, top);
        let gap = sub(moved(last, top), from);
        let missing = compose(last.0, inverse(now.0));
        for (i, (turn, shift)) in out.iter_mut().enumerate() {
            let share = (i + 1) as f64 / LEVELS as f64;
            let part = *Q::identity().slerp(&missing, share);
            *turn = compose(part, *turn);
            *shift = add(add(rot(part, sub(*shift, from)), from), mul(gap, share));
        }
        out
    }
}

impl Level {
    /// `fit` maps a drawn point of this part into the fitted body.
    pub(super) fn new(column: &Arc<Column>, site: Site, fit: impl Fn(Point) -> Point) -> Self {
        let rib = match site.kind {
            Kind::Bone | Kind::Disc => [[0.; 3]; 3],
            Kind::Rib | Kind::Cartilage => {
                CAGE[16 - site.level].map(|[x, y, z]| fit([if site.right { -x } else { x }, y, z]))
            }
        };
        Self {
            column: column.clone(),
            site,
            rib,
        }
    }
}

impl Carrier for Level {
    fn motion(&self, frame: &Frame) -> Motion {
        let all = self.column.motions(frame);
        let level = self.site.level;
        let own = all[level];
        match self.site.kind {
            Kind::Bone => own,
            Kind::Disc => {
                let pivot = self.column.pivots[level];
                let mut below = if level > 0 {
                    all[level - 1]
                } else {
                    joint(frame, 0, self.column.heads[0])
                };
                // The two bones carry the middle of the disc to nearly the same place.
                let ends = [below, own].map(|bone| moved(bone, pivot));
                debug_assert!(dist(ends[0], ends[1]) < 0.02);
                let half = *below.0.slerp(&own.0, 0.5);
                let middle = mul(add(ends[0], ends[1]), 0.5);
                (half, sub(middle, rot(half, pivot)))
            }
            Kind::Rib | Kind::Cartilage => {
                let [head, front, end] = self.rib;
                let cage = joint(frame, BREASTBONE, self.column.heads[2]);
                let [from, to] = [moved(own, head), moved(cage, end)];
                let lengths = [dist(head, front), dist(front, end)];
                let joint = meet([from, to, moved(cage, front)], lengths);
                if self.site.kind == Kind::Rib {
                    return towards(own.0, [head, front], from, joint);
                }
                towards(cage.0, [front, end], joint, to)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Atlas, transfer::Registration};
    use super::*;
    use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, Pose, parse};

    const PACK: &[u8] = include_bytes!("../../../../assets/anatomy.fpsolid");
    const PEOPLE: [&str; 3] = [EXAMPLE_ADULT, "26y woman 165cm 60kg", EXAMPLE_CHILD];
    /// Angles about every axis at the ends of their range, in degrees.
    const BENT: [&[(&str, f64)]; 5] = [
        &[("spine", 65.)],
        &[("spine", -28.)],
        &[("spine", 30.), ("lean", 20.), ("twist", 30.)],
        &[("neck", 50.), ("gaze", 40.)],
        &[("spine", 65.), ("neck", -40.)],
    ];

    fn names() -> Vec<String> {
        let group = |c, n: usize| (1..=n).rev().map(move |i| format!("{c}{i}"));
        group('L', 5)
            .chain(group('T', 12))
            .chain(group('C', 7))
            .collect()
    }

    fn bent(b: &Body, angles: &[(&str, f64)]) -> Frame {
        let mut pose = Pose::preset("stand").unwrap();
        for &(name, value) in angles {
            pose.set(name, value).unwrap();
        }
        b.pose(&pose).unwrap()
    }

    fn degrees(a: Q, b: Q) -> f64 {
        2. * compose(inverse(a), b).w.abs().min(1.).acos().to_degrees()
    }

    #[test]
    fn joints_lie_in_the_drawn_discs() {
        let a = Atlas::open(PACK).unwrap();
        let of = |id: &str| site(a.element(id).unwrap()).map(|s| (s.level, s.kind, s.right));
        for (i, name) in names().iter().enumerate() {
            assert_eq!(of(name), Some((i, Kind::Bone, false)));
            // The atlas turns on the axis without a disc.
            let Ok(disc) = a.element(&format!("DISC_{name}")) else {
                assert_eq!(name, "C1");
                continue;
            };
            assert_eq!(of(&disc.id), Some((i, Kind::Disc, false)));
            let [low, high] = a.mesh(&disc.id).unwrap().bounds_m();
            for k in [1, 2] {
                let middle = (low[k] + high[k]) / 2.;
                assert!((middle - BELOW[i][k - 1]).abs() < 0.0025, "{name} {middle}");
            }
        }
        assert_eq!(of("RIB_1_L"), Some((16, Kind::Rib, false)));
        assert_eq!(of("RIB_12_R"), Some((5, Kind::Bone, true)));
        assert_eq!(of("CARTILAGE_7_R"), Some((10, Kind::Cartilage, true)));
        for id in [
            "SACRUM",
            "TIBIA_L",
            "CLAVICLE_L",
            "STERNUM",
            "TALUS_R",
            "CRANIUM",
            "LOWER_CANINE_L",
        ] {
            assert_eq!(of(id), None, "{id}");
        }
    }

    #[test]
    fn a_bend_is_shared_among_all_discs() {
        for desc in PEOPLE {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let r = Registration::new(&b);
            let column = Column::new(&b, |p, j| r.place(p, j));
            for i in 0..RIG.len() {
                let whole: f64 = column.shares.iter().map(|row| row[i]).sum();
                assert!((whole - 1.).abs() < 1e-12);
            }
            for (turn, shift) in column.motions(&b.bind_frame()) {
                assert!(turn.w.abs() > 1. - 1e-12 && dist(shift, [0.; 3]) < 1e-9);
            }
            for angles in BENT {
                let f = bent(&b, angles);
                let all = column.motions(&f);
                // The atlas keeps its place under the skull.
                let top = column.pivots[LEVELS - 1];
                let atlas = all[LEVELS - 1];
                assert!(dist(moved(atlas, top), f.transform(&b, HEAD, top)) < 1e-9);
                assert!(degrees(atlas.0, f.world[HEAD]) < 1e-5);
                // No disc turns as far as the joint of the rig that used to carry whole blocks.
                let rig = (RIG.iter())
                    .map(|&j| degrees(Q::identity(), f.local[j]))
                    .fold(0., f64::max);
                let disc = (all.windows(2))
                    .map(|w| degrees(w[0].0, w[1].0))
                    .fold(degrees(f.world[0], all[0].0), f64::max);
                assert!(disc < 0.8 * rig, "{desc} {angles:?}: {disc} of {rig}");
                // The rig's own line gets shorter in a deep bend. The spine must not, so two
                // vertebrae carry the point they turn about to nearly the same place.
                // scripts/check_spine.py --people looks for bones that leave the skin.
                let mut below = joint(&f, 0, column.heads[0]);
                for (i, &bone) in all.iter().enumerate() {
                    let p = column.pivots[i];
                    let apart = dist(moved(below, p), moved(bone, p));
                    assert!(apart < 0.001, "{desc} {angles:?} {i}: {apart}");
                    below = bone;
                }
            }
        }
    }

    #[test]
    fn ribs_hang_on_the_spine_and_the_breastbone() {
        let a = Atlas::open(PACK).unwrap();
        for (i, [head, front, end]) in CAGE.into_iter().enumerate() {
            for (name, p) in [
                ("RIB", head),
                ("RIB", front),
                ("CARTILAGE", front),
                ("CARTILAGE", end),
            ] {
                let mesh = a.mesh(&format!("{name}_{}_L", i + 1)).unwrap();
                let near = (mesh.vertices.iter())
                    .map(|&v| dist(v, p))
                    .fold(f64::INFINITY, f64::min);
                // The points lie in the middle of a section up to 13 mm wide.
                assert!(near < 0.0065, "{name} {} {near}", i + 1);
            }
        }
        for desc in PEOPLE {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let r = Registration::new(&b);
            let column = Arc::new(Column::new(&b, |p, j| r.place(p, j)));
            for (angles, side) in (BENT.into_iter()).flat_map(|v| [(v, "L"), (v, "R")]) {
                let f = bent(&b, angles);
                let all = column.motions(&f);
                for i in 1..=CAGE.len() {
                    let [bone, cartilage] = ["RIB", "CARTILAGE"].map(|name| {
                        let part = a.element(&format!("{name}_{i}_{side}")).unwrap();
                        let j = part.main_joint;
                        Level::new(&column, site(part).unwrap(), |p| r.place(p, j))
                    });
                    let [head, front, end] = bone.rib;
                    let (rib, link) = (bone.motion(&f), cartilage.motion(&f));
                    assert!(dist(moved(rib, head), moved(all[17 - i], head)) < 1e-9);
                    assert!(dist(moved(rib, front), moved(link, front)) < 1e-9);
                    let goal = f.transform(&b, BREASTBONE, end);
                    let off = dist(moved(link, end), goal);
                    assert!(off < 1e-6, "{desc} {angles:?} {i} {side}: {off}");
                }
            }
        }
    }
}
