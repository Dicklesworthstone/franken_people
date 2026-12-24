//! A bent trunk turns a little at every disc. The rig has 11 joints from the pelvis to the skull, a
//! spine has 24, so blocks of two or three vertebrae used to tip against each other as one piece.
//! Here the long axis of every vertebra leans as the rig does, shared among the discs around
//! each joint, because the skin leans with it. How far each one turns about that axis follows what
//! living people do: a lumbar joint can hardly turn, and more than half of a turned head comes from
//! the joint below the atlas. The skin glides over that. A rib turns about its head on the vertebra, so
//! that its front end stays with the breastbone, and its cartilage joins the two. A breath lifts the
//! breastbone as far as the skin in front of it, and the ribs follow and swing outward.
use super::{Element, Mesh, export::face_normals, limb::Carrier};
use crate::{
    Body, Frame, Point,
    math::{Q, add, arc, axis, compose, dist, dot, length, mul, rot, sub, unit},
    rig::inverse,
};
use std::sync::Arc;

const Y: Point = [0., 1., 0.];
const Z: Point = [0., 0., 1.];
/// Joints of the rig from the lowest lumbar disc to the top of the chest. Four more carry the head.
const RIG: [usize; 7] = [41, 42, 43, 44, 45, 46, CHEST];
const CHEST: usize = 47;
const HEAD: usize = 103;
/// The joint whose place in the fitted body holds for all of the neck.
const NECK: usize = 102;
/// The joint of the rig that carries the breastbone.
const BREASTBONE: usize = 46;
const LEVELS: usize = 24;
/// Levels up to the first thoracic vertebra.
const TRUNK: usize = 17;
/// Degrees that each level turns to one side at most, from the sacrum up to the second thoracic vertebra.
/// Fujii and others 2007 give 1.2 to 1.7 for the lumbar levels, here their middle. The rest is from
/// Fujimori and others 2012.
const TWIST: [f64; TRUNK] = [
    1.45, 1.45, 1.45, 1.45, 1.45, 0.5, 1.3, 2.6, 2.7, 2.5, 2.3, 1.9, 1.8, 1.6, 1.4, 1.6, 1.2,
];
/// The same for a turned head, from the first thoracic vertebra up to the skull on the atlas:
/// Ishii and others 2004.
const GAZE: [f64; LEVELS + 1 - TRUNK] = [1.5, 1.6, 4.0, 4.6, 4.5, 2.2, 36.2, 1.7];
/// Degrees that a neck turned to the left leans to the left from its first to each further joint, up to
/// the axis. The two joints above undo it. Same source, and 0.3 of what it gives, because the rig
/// holds a turned head upright over the shoulders.
const TILT: [f64; LEVELS + 1 - TRUNK] = [0.36, 1.83, 3.42, 4.92, 6.54, 7.62, 4.86, 0.];
/// Shares of a nod with the chin going down. Between the axis and the last neck vertebra lie 45.5
/// degrees from chin up to chin down (Nagamoto and others 2014), fewest at both ends (Zhong and others
/// 2026). The atlas goes farthest on the axis (Panjabi and others 2001). The rest is estimated.
const DOWN: [f64; LEVELS + 1 - TRUNK] = [4., 6., 10., 11., 11., 7.5, 10., 5.];
/// The same with the chin going up. Here the skull goes farthest, on the atlas.
const UP: [f64; LEVELS + 1 - TRUNK] = [4., 6., 10., 11., 11., 7.5, 4., 17.9];
/// The front of the drawn breastbone at its top and at its lower end.
const BREAST: [Point; 2] = [[0., -0.078, 1.459], [0., -0.097, 1.262]];
/// The last rib whose cartilage reaches the breastbone. Each of the next three leans on the one above.
const LAST: usize = 7;
/// In a quiet breath the ribs lift their fronts by 0.8 of the angle by which they swing their sides up
/// (Luu and others 2021).
const SWING: f64 = 1.25;
/// Where the skull nods on the atlas, on the drawn body in metres.
const NODS: Point = [0., 0.014, 1.645];
/// How far behind the middle of its disc a vertebra tips, in metres: lumbar, thoracic, cervical.
/// These and the next three are the ones that keep the drawn joint faces 1 to 3 mm apart in most bends.
const BEHIND: [f64; 3] = [0.003, 0.008, 0.002];
/// How far below its disc it tips. The joint faces of the neck lie at 45 degrees, so a vertebra slides
/// along them only when it turns about a point in the body beneath. Lumbar faces stand upright. L5
/// turns in its disc, or its joint faces would close on the sacrum in a deep bend.
const UNDER: [f64; 3] = [0.005, 0.010, 0.014];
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

/// The lean of the long axis in a turn, and the turn about that axis before it, in degrees.
fn lean(turn: Q) -> (Q, f64) {
    let angle = 2. * (turn.z * turn.w.signum()).atan2(turn.w.abs()).to_degrees();
    (compose(turn, axis(Z, -angle)), angle)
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
    /// The point that each vertebra, and at last the skull, turns about in the fitted body at rest.
    pivots: [Point; LEVELS + 1],
    /// Share of the turn of each rig joint that each level of the trunk takes.
    shares: [[f64; RIG.len()]; TRUNK],
    /// Rest heads of the pelvis and of the joints of the head, the breastbone and the top of the chest.
    heads: [Point; 4],
    /// Both ends of the breastbone in the fitted body at rest, and their shifts by a litre of air.
    breast: [[Point; 2]; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// A vertebra, or a rib that ends free.
    Bone,
    /// The disc below a vertebra. It hangs on that and on the bone beneath.
    Disc,
    Rib,
    Cartilage,
    Breastbone,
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
    /// Head, front end and far end of the cartilage of this rib in the fitted body at rest, and
    /// before it those of the ribs that it leans on.
    rings: Vec<[Point; 3]>,
}

pub(super) fn site(part: &Element) -> Option<Site> {
    let id = part.id.as_str();
    let right = id.ends_with("_R");
    if id == "STERNUM" {
        return Some(Site {
            level: TRUNK - 1,
            kind: Kind::Breastbone,
            right,
        });
    }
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
        let mut shares = [[0.; RIG.len()]; TRUNK];
        for (i, &at) in drawn.iter().enumerate() {
            // A joint reaches as far as the next one on either side. Only one disc lies near the
            // lowest joint, so that one reaches half as far again.
            let up = (drawn.get(i + 1)).map_or_else(|| at - drawn[i - 1], |next| next - at);
            let down = if i > 0 { at - drawn[i - 1] } else { up };
            let up = if i > 0 { up } else { 1.5 * up };
            let near: [f64; TRUNK] = std::array::from_fn(|level| {
                let z = BELOW[level][1];
                let reach = if z > at { up } else { down };
                (1. - (z - at).abs() / reach).max(0.)
            });
            let sum: f64 = near.iter().sum();
            for (row, w) in shares.iter_mut().zip(near) {
                row[i] = w / sum;
            }
        }
        let carrier = |z| {
            let mut below = RIG.into_iter().chain(100..=NECK).rev();
            below.find(|&j| body.basis.joints[j].head_m[2] <= z)
        };
        Self {
            pivots: std::array::from_fn(|level| {
                let Some(&[y, z]) = BELOW.get(level) else {
                    return fit(NODS, HEAD as u8);
                };
                let part = usize::from(level >= 5) + usize::from(level >= TRUNK);
                let under = if level > 0 { UNDER[part] } else { 0. };
                fit(
                    [0., y + BEHIND[part], z - under],
                    carrier(z).unwrap_or(0) as u8,
                )
            }),
            shares,
            heads: [0, HEAD, BREASTBONE, CHEST].map(|j| body.joints[j].head_m),
            breast: [
                BREAST.map(|p| fit(p, BREASTBONE as u8)),
                body.breastbone_rise(BREAST),
            ],
        }
    }

    /// The motion of the breastbone from the bind posture to a frame.
    fn breastbone(&self, frame: &Frame) -> Motion {
        let still = joint(frame, BREASTBONE, self.heads[2]);
        if frame.breath_l == 0. {
            return still;
        }
        let [ends, rise] = self.breast;
        let [top, low] = [0, 1].map(|i| {
            let lifted = add(ends[i], mul(rise[i], frame.breath_l));
            moved(still, lifted)
        });
        let middle = |[a, b]: [Point; 2]| mul(add(a, b), 0.5);
        towards(still.0, [middle(ends), ends[1]], middle([top, low]), low)
    }

    /// The motion of every vertebra from the bind posture to a frame.
    fn motions(&self, frame: &Frame) -> [Motion; LEVELS] {
        let all = self.chain(frame);
        std::array::from_fn(|level| all[level])
    }

    /// The same, and then that of the skull, which ends exactly where the rig holds it.
    fn chain(&self, frame: &Frame) -> [Motion; LEVELS + 1] {
        let pelvis = frame.world[0];
        let on = |j: usize| compose(inverse(pelvis), frame.world[j]);
        // The first ribs make a tight ring with the breastbone, so the vertebra behind them turns as far
        // as that. The rig turns the top of the chest a little further, which is left to the neck.
        let twist = lean(on(BREASTBONE)).1;
        let chest = compose(lean(on(CHEST)).0, axis(Z, twist));
        let mut turns = [pelvis; LEVELS + 1];
        let mut now = Q::identity();
        for (turn, row) in turns.iter_mut().zip(&self.shares) {
            for (&j, &share) in RIG.iter().zip(row) {
                if share > 0. {
                    now = compose(now, *Q::identity().slerp(&frame.local[j], share));
                }
            }
            *turn = now;
        }
        // In smaller steps a bend and a lean mix a little differently. Spread the rest.
        let rest = compose(chest, inverse(now));
        let mut done = 0.;
        for (i, turn) in turns[..TRUNK].iter_mut().enumerate() {
            done += TWIST[i] / TWIST.iter().sum::<f64>();
            let part = *Q::identity().slerp(&rest, (i + 1) as f64 / TRUNK as f64);
            let (leant, _) = lean(compose(part, *turn));
            *turn = compose(pelvis, compose(leant, axis(Z, twist * done)));
        }
        let chest = compose(pelvis, chest);
        let (nod, gaze) = lean(compose(inverse(chest), frame.world[HEAD]));
        // 1 with the chin straight down, 0 straight up and one half for a lean to the side.
        let down = 0.5 + 0.5 * nod.x * nod.w.signum() / length([nod.x, nod.y, nod.z]).max(1e-12);
        let shares: [f64; LEVELS + 1 - TRUNK] = std::array::from_fn(|i| {
            let [up, low] = [UP, DOWN].map(|row| row[i] / row.iter().sum::<f64>());
            up + (low - up) * down
        });
        let whole: f64 = GAZE.iter().sum();
        let mut done = [0.; 2];
        for (i, turn) in turns[TRUNK..].iter_mut().enumerate() {
            done[0] += shares[i];
            done[1] += GAZE[i] / whole;
            let part = *Q::identity().slerp(&nod, done[0]);
            let (leant, _) = lean(compose(axis(Y, gaze * TILT[i] / whole), part));
            *turn = compose(chest, compose(leant, axis(Z, gaze * done[1])));
        }
        let mut out = turns.map(|turn| (turn, [0.; 3]));
        let mut now = joint(frame, 0, self.heads[0]);
        // Turning at other places ends a little off the rig. The trunk closes that gap by itself, so
        // that a nod leaves the ribs alone, and then the neck does.
        let ends = [
            (0..TRUNK, joint(frame, CHEST, self.heads[3])),
            (TRUNK..LEVELS + 1, joint(frame, HEAD, self.heads[1])),
        ];
        for (part, end) in ends {
            let count = part.len() as f64;
            let top = self.pivots[part.end.min(LEVELS)];
            for (out, &pivot) in out[part.clone()].iter_mut().zip(&self.pivots[part.clone()]) {
                now = (out.0, sub(moved(now, pivot), rot(out.0, pivot)));
                *out = now;
            }
            let gap = sub(moved(end, top), moved(now, top));
            for (i, (_, shift)) in out[part.clone()].iter_mut().enumerate() {
                *shift = add(*shift, mul(gap, (i + 1) as f64 / count));
            }
            now = out[part.end - 1];
        }
        out
    }
}

impl Level {
    /// The vertebra on top of a disc.
    pub(super) fn above(&self) -> Option<Self> {
        (self.site.kind == Kind::Disc).then(|| Self {
            column: self.column.clone(),
            site: Site {
                kind: Kind::Bone,
                ..self.site
            },
            rings: Vec::new(),
        })
    }

    pub(super) fn new(column: &Arc<Column>, site: Site, fit: impl Fn(Point) -> Point) -> Self {
        let rings = match site.kind {
            Kind::Bone | Kind::Disc | Kind::Breastbone => Vec::new(),
            Kind::Rib | Kind::Cartilage => {
                let rib = TRUNK - site.level;
                let side = |[x, y, z]: Point| fit([if site.right { -x } else { x }, y, z]);
                (rib.min(LAST)..=rib)
                    .map(|i| CAGE[i - 1].map(side))
                    .collect()
            }
        };
        Self {
            column: column.clone(),
            site,
            rings,
        }
    }
}

/// Share of every drawn point of a disc that follows the vertebra above it. The two faces keep to
/// their bones, and the wall between them bulges and stretches.
pub(super) fn upward(site: Site, mesh: &Mesh) -> Vec<f64> {
    /// Cosine of the angle to the axis at which a face passes into the wall.
    const FACE: f64 = 0.5;
    let level = site.level;
    let [low, high] = [level.saturating_sub(1), level + 1].map(|i| BELOW[i]);
    let up = unit([0., high[0] - low[0], high[1] - low[1]]);
    let normals = face_normals(&mesh.vertices, &mesh.triangles);
    let to = |way: f64| {
        let face: Vec<_> = (mesh.vertices.iter().zip(&normals))
            .filter(|(_, n)| way * dot(**n, up) > FACE)
            .map(|(&p, _)| p)
            .collect();
        move |p| (face.iter().map(|&q| dist(p, q))).fold(f64::INFINITY, f64::min)
    };
    let (floor, roof) = (to(-1.), to(1.));
    (mesh.vertices.iter())
        .map(|&p| {
            let (a, b) = (floor(p), roof(p));
            a / (a + b)
        })
        .collect()
}

/// A collarbone. Its inner end stays with the breastbone, its outer end with the shoulder.
#[derive(Debug)]
pub(super) struct Collar {
    pub(super) column: Arc<Column>,
    /// The joint of the rig at its inner end, and both ends in the fitted body at rest.
    pub(super) joint: usize,
    pub(super) ends: [Point; 2],
}

impl Carrier for Collar {
    fn motion(&self, frame: &Frame) -> Motion {
        let still = joint(frame, self.joint, self.ends[0]);
        if frame.breath_l == 0. {
            return still;
        }
        let breast = joint(frame, BREASTBONE, self.column.heads[2]);
        let away = rot(inverse(breast.0), sub(moved(still, self.ends[0]), breast.1));
        let inner = moved(self.column.breastbone(frame), away);
        towards(still.0, self.ends, inner, moved(still, self.ends[1]))
    }
}

impl Carrier for Level {
    fn motion(&self, frame: &Frame) -> Motion {
        let all = self.column.motions(frame);
        let level = self.site.level;
        let own = all[level];
        match self.site.kind {
            Kind::Bone => own,
            Kind::Disc if level > 0 => all[level - 1],
            Kind::Disc => joint(frame, 0, self.column.heads[0]),
            Kind::Breastbone => self.column.breastbone(frame),
            Kind::Rib => self.ring(frame, &all)[0],
            Kind::Cartilage => self.ring(frame, &all)[1],
        }
    }
}

impl Level {
    /// The motions of this rib and of its cartilage.
    fn ring(&self, frame: &Frame, all: &[Motion; LEVELS]) -> [Motion; 2] {
        // What the cartilage ends on, without air and with it.
        let mut calm = joint(frame, BREASTBONE, self.column.heads[2]);
        let mut hold = self.column.breastbone(frame);
        let mut both = [hold; 2];
        for (k, &[head, front, end]) in self.rings.iter().enumerate() {
            let own = all[self.site.level + self.rings.len() - 1 - k];
            let from = moved(own, head);
            let lengths = [dist(head, front), dist(front, end)];
            let hang = |hold: Motion, goal: Point| {
                let to = moved(hold, end);
                let hinge = meet([from, to, goal], lengths);
                [
                    towards(own.0, [head, front], from, hinge),
                    towards(hold.0, [front, end], hinge, to),
                ]
            };
            let still = hang(calm, moved(calm, front));
            both = still;
            if frame.breath_l != 0. {
                // In a breath the front end of a rib goes as far as the end of its cartilage.
                let to = moved(hold, end);
                let rise = sub(to, moved(calm, end));
                both = hang(hold, add(moved(calm, front), rise));
                if k == 0 {
                    // It also swings up and out like the handle of a bucket, about the line from the
                    // spine to the breastbone. Ribs that lean on it go along.
                    let line = sub(to, from);
                    let along = unit(line);
                    let lift = length(sub(rise, mul(along, dot(rise, along)))) / length(line);
                    let out = if self.site.right { -SWING } else { SWING };
                    let swing = axis(along, out * lift.to_degrees());
                    both = both.map(|(turn, shift)| {
                        let shift = add(from, rot(swing, sub(shift, from)));
                        (compose(swing, turn), shift)
                    });
                }
            }
            (calm, hold) = (still[1], both[1]);
        }
        both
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
        assert_eq!(of("STERNUM"), Some((16, Kind::Breastbone, false)));
        for id in [
            "SACRUM",
            "TIBIA_L",
            "CLAVICLE_L",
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
            for (turn, shift) in column.chain(&b.bind_frame()) {
                assert!(turn.w.abs() > 1. - 1e-12 && dist(shift, [0.; 3]) < 1e-9);
            }
            for angles in BENT {
                let f = bent(&b, angles);
                let all = column.chain(&f);
                // The column ends at the skull, and the chest sits where the rig turns it.
                let top = column.pivots[LEVELS];
                let skull = all[LEVELS];
                assert!(dist(moved(skull, top), f.transform(&b, HEAD, top)) < 1e-9);
                assert!(degrees(skull.0, f.world[HEAD]) < 1e-5);
                // Its topmost vertebra leans as the rig does and turns with the breastbone.
                let on = |turn| lean(compose(inverse(f.world[0]), turn));
                let ring = on(all[TRUNK - 1].0);
                assert!(degrees(ring.0, on(f.world[CHEST]).0) < 1e-5);
                assert!((ring.1 - on(f.world[BREASTBONE]).1).abs() < 1e-6);
                // No disc turns as far as the joint of the rig that used to carry whole blocks.
                let rig = (RIG.iter().chain(&[100, 101, 102, HEAD]))
                    .map(|&j| degrees(Q::identity(), f.local[j]))
                    .fold(0., f64::max);
                let disc = (all[..LEVELS - 1].windows(2))
                    .map(|w| degrees(w[0].0, w[1].0))
                    .fold(degrees(f.world[0], all[0].0), f64::max);
                assert!(disc < 0.8 * rig, "{desc} {angles:?}: {disc} of {rig}");
                // The rig's own line gets shorter in a deep bend. The spine must not, so two
                // vertebrae carry the point they turn about to nearly the same place. In living
                // necks that is off by more, because a vertebra slides on its joint faces.
                // scripts/check_spine.py --people looks for bones that leave the skin.
                let mut below = joint(&f, 0, column.heads[0]);
                for (i, &bone) in all.iter().enumerate() {
                    let p = column.pivots[i];
                    let apart = dist(moved(below, p), moved(bone, p));
                    let most = if i < TRUNK { 0.001 } else { 0.002 };
                    assert!(apart < most, "{desc} {angles:?} {i}: {apart}");
                    below = bone;
                }
            }
        }
    }

    #[test]
    fn every_level_turns_as_far_as_in_living_people() {
        let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let r = Registration::new(&b);
        let column = Column::new(&b, |p, j| r.place(p, j));
        let whole = [TWIST.iter().sum::<f64>(), GAZE.iter().sum()];
        let turned = [("twist", whole[0]), ("gaze", whole[1])];
        let levels = [&TWIST[..], &GAZE[..]].concat();
        // A lean and a bend at the same time leave the turn about the long axis alone.
        for more in [&[][..], &[("spine", 30.), ("lean", 15.), ("neck", -20.)]] {
            let f = bent(&b, &[&turned, more].concat());
            let mut last = [Q::identity(); 2];
            let mut sums = [0.; 2];
            for (i, (turn, _)) in column.chain(&f).into_iter().enumerate() {
                let k = usize::from(i >= TRUNK);
                let base = [f.world[0], column.chain(&f)[TRUNK - 1].0][k];
                let now = compose(inverse(base), turn);
                sums[k] += levels[i];
                let at = lean(now).1;
                let want = lean(compose(inverse(base), f.world[[BREASTBONE, HEAD][k]])).1;
                assert!(
                    (at / want - sums[k] / whole[k]).abs() < 1e-6,
                    "{more:?} {i} {at}"
                );
                if more.is_empty() {
                    // A little less in the trunk, because the breastbone goes less far than `twist`.
                    let step = lean(compose(inverse(last[k]), now)).1;
                    let full = levels[i] * want / whole[k];
                    assert!((step - full).abs() < 1e-3, "{i} {step}");
                }
                last[k] = now;
            }
        }
    }

    #[test]
    fn a_nod_leaves_the_trunk_alone() {
        for desc in PEOPLE {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let r = Registration::new(&b);
            let column = Column::new(&b, |p, j| r.place(p, j));
            let still = column.chain(&bent(&b, &[("spine", 20.)]));
            for more in [("neck", 55.), ("neck", -50.), ("gaze", 75.)] {
                let all = column.chain(&bent(&b, &[("spine", 20.), more]));
                for (one, other) in still[..TRUNK].iter().zip(&all) {
                    assert!(degrees(one.0, other.0) < 1e-5 && dist(one.1, other.1) < 1e-9);
                }
                assert!(degrees(still[TRUNK].0, all[TRUNK].0) > 0.5);
            }
        }
    }

    #[test]
    fn a_disc_keeps_to_the_bones_on_both_sides() {
        let a = Atlas::open(PACK).unwrap();
        let near = |p, bone: &Mesh| {
            (bone.vertices.iter())
                .map(|&v| dist(v, p))
                .fold(f64::INFINITY, f64::min)
        };
        let order = names();
        for (i, name) in order[..LEVELS - 1].iter().enumerate() {
            let disc = a.element(&format!("DISC_{name}")).unwrap();
            let mesh = a.mesh(&disc.id).unwrap();
            let low = if i > 0 { &order[i - 1] } else { "SACRUM" };
            let [low, high] = [low, name].map(|id| a.mesh(id).unwrap());
            let shares = upward(site(disc).unwrap(), &mesh);
            for (&p, share) in mesh.vertices.iter().zip(shares) {
                assert!((0. ..=1.).contains(&share), "{name} {share}");
                let (a, b) = (near(p, &low), near(p, &high));
                if a.min(b) < 0.0025 && a.max(b) > 2. * a.min(b) {
                    assert_eq!(share > 0.5, b < a, "{name} {share} at {a} and {b}");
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
                let mut above = joint(&f, BREASTBONE, column.heads[2]);
                for i in 1..=CAGE.len() {
                    let [bone, cartilage] = ["RIB", "CARTILAGE"].map(|name| {
                        let part = a.element(&format!("{name}_{i}_{side}")).unwrap();
                        let j = part.main_joint;
                        Level::new(&column, site(part).unwrap(), |p| r.place(p, j))
                    });
                    let [head, front, end] = *bone.rings.last().unwrap();
                    let (rib, link) = (bone.motion(&f), cartilage.motion(&f));
                    assert!(dist(moved(rib, head), moved(all[17 - i], head)) < 1e-9);
                    assert!(dist(moved(rib, front), moved(link, front)) < 1e-9);
                    // The first seven cartilages reach the breastbone. The next lean on the one above.
                    let off = dist(moved(link, end), moved(above, end));
                    assert!(off < 1e-6, "{desc} {angles:?} {i} {side}: {off}");
                    if i >= LAST {
                        above = link;
                    }
                }
            }
        }
    }

    #[test]
    fn a_breath_lifts_the_breastbone_and_swings_the_ribs_up_and_out() {
        let a = Atlas::open(PACK).unwrap();
        for desc in PEOPLE {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let r = Registration::new(&b);
            let mut pose = Pose::preset("stand").unwrap();
            let still = b.pose(&pose).unwrap();
            pose.breath_l = b.quiet_breath_l();
            let full = b.pose(&pose).unwrap();
            let shifts = |id: &str| -> Vec<(Point, Point)> {
                let bound = r.bind(a.element(id).unwrap(), &a.mesh(id).unwrap());
                let [from, to] = [&still, &full].map(|f| r.pose(&bound, f).unwrap());
                from.into_iter()
                    .zip(to)
                    .map(|(p, q)| (p, sub(q, p)))
                    .collect()
            };
            let bone = shifts("STERNUM");
            for (_, d) in &bone {
                assert!(d[1] < 0. && d[2] > 0. && d[0].abs() < 1e-9, "{desc} {d:?}");
            }
            let by_height = |p: &&(Point, Point), q: &&(Point, Point)| p.0[2].total_cmp(&q.0[2]);
            let [top, low] = [
                bone.iter().max_by(by_height).unwrap().1,
                bone.iter().min_by(by_height).unwrap().1,
            ];
            // De Groote and others (1997) measured 3 to 5 mm in seated adults, on the skin at the third and
            // the fifth cartilage.
            for i in [3, 5] {
                let level = r.place(CAGE[i - 1][2], BREASTBONE as u8)[2];
                let away = |p: &&(Point, Point)| (p.0[2] - level).abs();
                let near = (bone.iter()).min_by(|p, q| away(p).total_cmp(&away(q)));
                let way = length(near.unwrap().1);
                let least = if desc == EXAMPLE_CHILD { 0. } else { 0.003 };
                assert!((least..0.005).contains(&way), "{desc} cartilage {i} {way}");
            }
            // The upper ribs turn at least as far as the lower ones (Wilson and others 1987), and they are
            // shorter. So the top of the breastbone moves less than its lower end, but not much less.
            let share = length(top) / length(low);
            assert!(
                (0.6..1.).contains(&share),
                "{desc} top of the breastbone {share}"
            );
            for i in 1..=CAGE.len() {
                for (side, out) in [("L", 1.), ("R", -1.)] {
                    let id = format!("RIB_{i}_{side}");
                    let all = shifts(&id);
                    let widest = |v: &&(Point, Point)| v.0[0] * out;
                    let (_, d) = (all.iter())
                        .max_by(|p, q| widest(p).total_cmp(&widest(q)))
                        .unwrap();
                    assert!(d[2] > 0., "{desc} {id} {d:?}");
                    // The first rib lies flat, so its side rises but hardly widens the chest.
                    let wider = d[0] * out;
                    let limits = if i == 1 { -0.0003..0.0003 } else { 0.0..0.004 };
                    assert!(limits.contains(&wider), "{desc} {id} {wider} {d:?}");
                    // The back end stays on its vertebra, which a breath does not move.
                    let site = site(a.element(&id).unwrap()).unwrap();
                    let column = Arc::new(Column::new(&b, |p, j| r.place(p, j)));
                    let j = a.element(&id).unwrap().main_joint;
                    let rib = Level::new(&column, site, |p| r.place(p, j));
                    let [was, is] =
                        [&still, &full].map(|f| moved(rib.motion(f), rib.rings.last().unwrap()[0]));
                    assert!(dist(was, is) < 1e-9);
                }
            }
            // The inner end of a collarbone keeps its distance from the breastbone.
            let near = |id: &str, way: f64| {
                let ends = shifts(id);
                (ends.into_iter())
                    .min_by(|p, q| (p.0[0] * way).total_cmp(&(q.0[0] * way)))
                    .unwrap()
                    .1
            };
            for (id, way) in [("CLAVICLE_L", 1.), ("CLAVICLE_R", -1.)] {
                let off = dist(near(id, way), top);
                assert!(off < 0.001, "{desc} {id} {off}");
            }
        }
    }
}
