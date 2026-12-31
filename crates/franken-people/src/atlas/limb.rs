//! Bones of the shoulder, arm and hand in a fitted person. The map of the skin widens with
//! weight and stretches a joint out of round, so each bone runs between its own two joints
//! instead. Its thickness and both ends change evenly with stature, and the shaft takes up the
//! rest of the length. Where a bone lies right under thin skin, the space around it gives way.
use crate::{
    Body, Frame, Person, Point, Sex,
    basis::Region,
    math::{Q, add, arc, compose, dot, length, mul, rot, sub, unit},
    rig::inverse,
    shape::smooth,
};
use std::sync::Arc;
mod support;
pub(crate) use support::support_arms;

/// The left collarbone. The right limb follows 26 joints later.
const FIRST: usize = 48;
const COUNT: usize = 26;
/// Middle of the inner border of the drawn left shoulder blade, and the rib beneath it.
const BORDER: Point = [0.068, 0.088, 1.400];
const RIB: Point = [0.0651, 0.0805, 1.3982];
/// Centre of the radial head on its seat, and the head of the ulna at the wrist, drawn left.
const SEATS: [Point; 2] = [[0.33653, 0.00841, 1.17191], [0.41413, 0.00293, 0.94927]];
/// Height of the drawn body in metres.
const DRAWN: f64 = 1.8;
/// How much slimmer a woman's bones are than a man's at the same height.
const SLIMMER: f64 = 0.05;
/// How much smaller a child's blade is for its height than that of an adult. Its height without
/// the edges that harden last is about 52.7 mm and 5.05 mm for each year (Cardoso and others 2017).
const YOUNG_BLADE: f64 = 0.15;

/// Skin that has to stay over a bone, and the reach of a dent on the drawn body, in metres.
const COVER: [f64; 2] = [0.0022, 0.018];
const THUMB: [f64; 2] = [0.0013, 0.007];
/// Points of the drawn left bones right under the skin, with the joint that carries them:
/// the collarbone, the roof of the shoulder, the spine and the outer edge of the blade, both knobs of the elbow,
/// the end of the radius, the outer sesamoid and the first bone of the thumb.
const SITES: [(usize, Point); 28] = [
    (48, [0.1552, -0.0285, 1.4965]),
    (48, [0.132, -0.045, 1.483]),
    (48, [0.117, -0.053, 1.479]),
    (48, [0.103, -0.062, 1.474]),
    (48, [0.087, -0.070, 1.471]),
    (48, [0.071, -0.076, 1.468]),
    (48, [0.053, -0.082, 1.465]),
    (48, [0.035, -0.081, 1.465]),
    (49, [0.178, -0.005, 1.508]),
    (49, [0.177, 0.012, 1.507]),
    (49, [0.192, 0.019, 1.504]),
    (49, [0.178, 0.029, 1.504]),
    (49, [0.1859, 0.0363, 1.4995]),
    (49, [0.175, 0.045, 1.496]),
    (49, [0.167, 0.057, 1.486]),
    (49, [0.150, 0.062, 1.474]),
    (49, [0.137, 0.068, 1.465]),
    (49, [0.122, 0.075, 1.459]),
    (49, [0.106, 0.083, 1.454]),
    (49, [0.091, 0.090, 1.448]),
    (49, [0.1035, 0.0806, 1.3206]),
    (49, [0.1128, 0.0765, 1.3306]),
    (49, [0.1226, 0.0678, 1.3458]),
    (50, [0.339, 0.019, 1.205]),
    (50, [0.283, 0.019, 1.181]),
    (53, [0.427, -0.026, 0.953]),
    (55, [0.4141, -0.0502, 0.8686]),
    (56, [0.424, -0.0656, 0.8529]),
];

/// Distance in the drawn body to the shallow part of either shoulder
/// bone. Use the same landmarks that carry the rest fit.
pub(crate) fn shoulder_distance([x, y, z]: Point) -> f64 {
    let p = [x.abs(), y, z];
    SITES
        .iter()
        .filter(|(k, _)| *k == FIRST || *k == FIRST + 1)
        .map(|&(_, site)| {
            let d = sub(p, site);
            dot(d, d)
        })
        .fold(f64::INFINITY, f64::min)
        .sqrt()
}

#[derive(Clone, Copy)]
struct Limb {
    rest: Point,
    head: Point,
    way: Point,
    turn: Q,
    /// Drawn and fitted length.
    long: [f64; 2],
    even: f64,
    /// Share of the length at each end that keeps its form.
    end: f64,
}

impl Limb {
    fn new(rest: [Point; 2], fitted: [Point; 2], even: f64, end: f64) -> Self {
        let (from, to) = (sub(rest[1], rest[0]), sub(fitted[1], fitted[0]));
        Self {
            rest: rest[0],
            head: fitted[0],
            way: unit(from),
            turn: arc(from, to),
            long: [length(from), length(to)],
            even,
            end,
        }
    }

    fn place(&self, p: Point) -> Point {
        let from = sub(p, self.rest);
        let z = dot(from, self.way);
        let across = sub(from, mul(self.way, z));
        let ([drawn, fitted], k) = (self.long, self.even);
        let end = self.end * drawn;
        let along = if z < end {
            k * z
        } else if z > drawn - end {
            fitted - k * (drawn - z)
        } else {
            let t = (z - end) / (drawn - 2. * end);
            k * end + t * (fitted - 2. * k * end)
        };
        let here = add(mul(across, k), mul(self.way, along));
        add(self.head, rot(self.turn, here))
    }
}

struct Dent {
    at: Point,
    by: Point,
    wide: f64,
}

/// Turning the hand rolls the radius around the ulna. Its head stays on the seat at the elbow
/// and its lower end turns about the wrist. The ulna does not roll. It swings a few degrees to
/// stay beside the radius. No joint of the rig moves like either bone.
#[derive(Debug)]
pub(super) struct Forearm {
    elbow: usize,
    radius: bool,
    ends: [Point; 2],
    seats: [Point; 2],
}

/// A bone that moves as one piece, though not with any single joint of the rig.
pub(super) trait Carrier: std::fmt::Debug + Send + Sync {
    /// The turn and the shift that take this bone from the bind posture to a frame.
    fn motion(&self, frame: &Frame) -> (Q, Point);
}

impl Carrier for Forearm {
    fn motion(&self, frame: &Frame) -> (Q, Point) {
        // The rig gives each half of the forearm one half of the turn.
        let half = frame.local[self.elbow + 1];
        let base = compose(frame.world[self.elbow], inverse(half));
        let whole = compose(half, half);
        let ([elbow, wrist], [seat, knob]) = (self.ends, self.seats);
        let up = sub(seat, wrist);
        let roll = compose(arc(rot(whole, up), up), whole);
        let (turn, pivot) = if self.radius {
            (roll, wrist)
        } else {
            let beside = add(wrist, rot(roll, sub(knob, wrist)));
            (arc(sub(knob, elbow), sub(beside, elbow)), elbow)
        };
        let world = compose(base, turn);
        let from = add(frame.heads[self.elbow], rot(base, sub(pivot, elbow)));
        (world, sub(from, rot(world, pivot)))
    }
}

pub(super) struct Arms {
    limbs: [[Limb; COUNT]; 2],
    dents: [Vec<Dent>; 2],
    forearms: [[Arc<Forearm>; 2]; 2],
}

fn pressed(p: Point, dents: &[Dent]) -> Point {
    dents.iter().fold(p, |sum, dent| add(sum, dent.at(p)))
}

fn mirror([x, y, z]: Point, side: usize) -> Point {
    [if side == 0 { x } else { -x }, y, z]
}

fn thickness(person: &Person) -> f64 {
    let female =
        f64::from(person.request.sex == Sex::Female) * smooth(person.request.age_years, 7., 18.);
    person.height_m / DRAWN * (1. - SLIMMER * female)
}

impl Arms {
    pub(super) fn hold(joint: u8) -> bool {
        (FIRST..FIRST + 2 * COUNT).contains(&usize::from(joint))
    }

    pub(super) fn new(body: &Body) -> Self {
        let even = thickness(&body.person);
        let limbs = [0, 1].map(|side| {
            Self::limbs(
                body.basis,
                &body.joints,
                &body.skeleton,
                body.person.request.age_years,
                side,
                even,
            )
        });
        let skin = body
            .collider(&body.bind_frame())
            .expect("the bind frame of this body");
        let dents = [0, 1].map(|side| {
            // Each site: where it lies, the way out through the skin, and the cover it lacks.
            let sites = SITES.map(|(joint, p)| {
                let at = limbs[side][joint - FIRST].place(mirror(p, side));
                let near = skin.query(at).expect("a finite point");
                let [cover, wide] = if joint > FIRST + 6 { THUMB } else { COVER };
                let lack = cover + near.signed_distance_m;
                (at, near.normal, lack, wide * even)
            });
            let mut lack = sites.map(|s| s.2);
            let mut dents = Vec::new();
            // Every dent helps the sites around it, so deal with the worst one each time.
            while dents.len() < 80 {
                let worst = (0..lack.len())
                    .max_by(|&a, &b| lack[a].total_cmp(&lack[b]))
                    .expect("a list of sites");
                if lack[worst] < 5e-5 {
                    break;
                }
                let (at, out, _, wide) = sites[worst];
                let dent = Dent {
                    at,
                    by: mul(out, -lack[worst]),
                    wide,
                };
                for (l, (p, out, ..)) in lack.iter_mut().zip(&sites) {
                    *l += dot(dent.at(*p), *out);
                }
                dents.push(dent);
            }
            dents
        });
        let forearms = [0, 1].map(|side| {
            let elbow = FIRST + 4 + side * COUNT;
            [false, true].map(|radius| {
                Arc::new(Forearm {
                    elbow,
                    radius,
                    ends: [elbow, elbow + 2].map(|j| body.joints[j].head_m),
                    seats: SEATS
                        .map(|p| pressed(limbs[side][4].place(mirror(p, side)), &dents[side])),
                })
            })
        });
        Self {
            limbs,
            dents,
            forearms,
        }
    }

    fn limbs(
        draw: &crate::basis::Basis,
        fit: &[crate::Joint],
        skeleton: &crate::skeleton::Skeleton,
        age: f64,
        side: usize,
        even: f64,
    ) -> [Limb; COUNT] {
        let first = FIRST + side * COUNT;
        let limb = |a: usize, b: usize, end: f64| {
            let ends = |joints: &[crate::Joint]| [a, b].map(|j| joints[first + j].head_m);
            Limb::new(ends(&draw.joints), ends(fit), even, end)
        };
        // The last bone of a finger ends in its tip.
        let tip = |a: usize| {
            let ends =
                |joints: &[crate::Joint]| [joints[first + a].head_m, joints[first + a].tail_m];
            Limb::new(ends(&draw.joints), ends(fit), even, 0.3)
        };
        // The blade hangs between the shoulder joint and the ribs it glides on.
        let (border, rib) = (mirror(BORDER, side), mirror(RIB, side));
        let on_ribs = add(
            skeleton.place(Region::Body, rib),
            mul(sub(border, rib), even),
        );
        let shoulder = first + 2;
        let blade_even = even * (1. - YOUNG_BLADE * smooth(age, 18., 11.));
        let blade = Limb::new(
            [draw.joints[shoulder].head_m, border],
            [fit[shoulder].head_m, on_ribs],
            blade_even,
            0.42,
        );
        let end = draw.joints[first + 1].head_m;
        let collar = Limb::new(
            [draw.joints[first].head_m, end],
            [fit[first].head_m, blade.place(end)],
            even,
            0.2,
        );
        std::array::from_fn(|j| match j {
            0 => collar,
            1 => blade,
            2 | 3 => limb(2, 4, 0.3),
            4 | 5 => limb(4, 6, 0.3),
            6 => limb(6, 15, 0.46),
            22 => limb(6, 23, 0.42),
            10 | 14 | 18 => limb(6, j + 1, 0.46),
            9 | 13 | 17 | 21 | 25 => tip(j),
            _ => limb(j, j + 1, 0.3),
        })
    }

    /// Where a drawn point of this joint's bone lies in the fitted body.
    pub(super) fn place(&self, p: Point, joint: u8) -> Point {
        let j = usize::from(joint) - FIRST;
        let (side, j) = (j / COUNT, j % COUNT);
        pressed(self.limbs[side][j].place(p), &self.dents[side])
    }

    pub(super) fn forearm(&self, joint: u8) -> Option<Arc<Forearm>> {
        let j = usize::from(joint) - FIRST;
        let bones = &self.forearms[j / COUNT];
        match j % COUNT {
            4 => Some(bones[0].clone()),
            5 => Some(bones[1].clone()),
            _ => None,
        }
    }
}

impl Dent {
    fn at(&self, p: Point) -> Point {
        let from = sub(p, self.at);
        mul(
            self.by,
            (-dot(from, from) / (2. * self.wide * self.wide)).exp(),
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Body, Point, Pose,
        atlas::{Atlas, Element, Mesh, Registration},
        math::{bounds, cross, dist, dot, length, sub},
        parse,
    };
    use std::f64::consts::TAU;

    const PACK: &[u8] = include_bytes!("../../../../assets/anatomy.fpsolid");
    const SIDES: [(&str, usize); 2] = [("L", 48), ("R", 74)];

    fn body(who: &str) -> Body {
        Body::fit(&parse(who).unwrap()).unwrap()
    }

    fn stand(edits: &[String]) -> Pose {
        let mut pose = Pose::preset("stand").unwrap();
        for edit in edits {
            pose.edit(edit).unwrap();
        }
        pose
    }

    /// How often the mesh goes round a point: 1 inside, 0 outside.
    fn winding(points: &[Point], faces: &[[u32; 3]], p: Point) -> f64 {
        let angle = |face: &[u32; 3]| {
            let [a, b, c] = face.map(|i| sub(points[i as usize], p));
            let [x, y, z] = [a, b, c].map(length);
            let flat = x * y * z + dot(a, b) * z + dot(b, c) * x + dot(c, a) * y;
            dot(a, cross(b, c)).atan2(flat)
        };
        faces.iter().map(angle).sum::<f64>() / TAU
    }

    /// Deepest that points of one bone lie inside another, judged by its nearest point.
    fn overlap(a: &[Point], b: &[Point], faces: &[[u32; 3]]) -> f64 {
        let [lo, hi] = bounds(b);
        (a.iter())
            .filter(|p| (0..3).all(|k| p[k] > lo[k] && p[k] < hi[k]))
            .filter(|&&p| winding(b, faces, p) > 0.5)
            .map(|&p| b.iter().map(|&q| dist(p, q)).fold(f64::INFINITY, f64::min))
            .fold(0., f64::max)
    }

    struct Bones<'a> {
        atlas: &'a Atlas<'a>,
        fit: Registration<'a>,
    }
    impl Bones<'_> {
        fn part(&self, name: &str, side: &str) -> (&Element, Mesh) {
            let id = format!("{name}_{side}");
            (
                self.atlas.element(&id).unwrap(),
                self.atlas.mesh(&id).unwrap(),
            )
        }
    }

    #[test]
    fn a_hand_has_its_twenty_seven_bones() {
        let atlas = Atlas::open(PACK).unwrap();
        for (side, first) in SIDES {
            let held = |from: usize, to: usize| {
                (atlas.elements().iter())
                    .filter(|e| (first + from..first + to).contains(&usize::from(e.main_joint)))
                    .filter(|e| e.layer == "bone" && e.id.ends_with(side))
                    .map(|e| e.id.as_str())
                    .collect::<Vec<_>>()
            };
            let (small, hand): (Vec<_>, Vec<_>) = held(6, 26)
                .into_iter()
                .partition(|id| id.contains("SESAMOID"));
            assert_eq!((hand.len(), small.len()), (27, 2), "{hand:?}");
            assert_eq!(held(0, 6).len(), 5);
            assert_eq!(held(6, 7).len(), 8);
        }
    }

    #[test]
    fn both_thumb_metacarpals_stay_under_the_skin_as_the_thumb_lifts() {
        let atlas = Atlas::open(PACK).unwrap();
        let b = body("28y woman 188cm 55kg 18% body fat");
        let bones = Bones {
            atlas: &atlas,
            fit: Registration::new(&b),
        };
        for pose in ["stand", "squat", "seated", "drive"] {
            let frame = b.pose(&Pose::preset(pose).unwrap()).unwrap();
            let skin = b.collider(&frame).unwrap();
            for (side, _) in SIDES {
                let (e, mesh) = bones.part("METACARPAL_1", side);
                let bound = bones.fit.bind(e, &mesh);
                let points = bones.fit.pose(&bound, &frame).unwrap();
                let report = skin.containment(&points, points.len()).unwrap();
                assert_eq!(report.tested, mesh.vertices.len());
                assert_eq!(report.ambiguous, 0, "{pose} {side} {report:?}");
                assert_eq!(report.outside, 0, "{pose} {side} {report:?}");
            }
        }
    }

    #[test]
    fn every_site_lies_on_the_bone_that_it_guards() {
        let atlas = Atlas::open(PACK).unwrap();
        for (joint, p) in super::SITES.into_iter().chain([super::support::FRONT]) {
            let gap = (atlas.elements().iter())
                .filter(|e| usize::from(e.main_joint) == joint && e.layer == "bone")
                .flat_map(|e| atlas.mesh(&e.id).unwrap().vertices)
                .map(|q| dist(p, q))
                .fold(f64::INFINITY, f64::min);
            assert!(gap < 0.002, "{joint} {p:?} {gap}");
        }
    }

    /// Radius and ulna touch at both ends and never pass through each other. Carried by the
    /// joints of the rig alone they do both wrong, which is the control.
    #[test]
    fn the_radius_rolls_around_the_ulna() {
        let atlas = Atlas::open(PACK).unwrap();
        for who in [
            "28y man 180cm 78kg",
            "26y woman 165cm 60kg",
            "8y boy 128cm 26kg",
        ] {
            let b = body(who);
            let bones = Bones {
                atlas: &atlas,
                fit: Registration::new(&b),
            };
            let size = b.person.height_m / 1.8;
            for (side, name) in [("L", "left"), ("R", "right")] {
                let [radius, ulna, humerus] =
                    ["RADIUS", "ULNA", "HUMERUS"].map(|k| bones.part(k, side));
                let rows = [&radius, &ulna, &humerus].map(|(e, m)| bones.fit.bind(e, m));
                let mut seat = Vec::new();
                for turn in [-75, 0, 80] {
                    for elbow in [0, 90] {
                        let pose = stand(&[
                            format!("{name}.pronate={turn}"),
                            format!("{name}.elbow={elbow}"),
                        ]);
                        let frame = b.pose(&pose).unwrap();
                        let [r, u, h] = rows
                            .each_ref()
                            .map(|rows| bones.fit.pose(rows, &frame).unwrap());
                        for (a, b, faces) in [
                            (&r, &u, &ulna.1.triangles),
                            (&r, &h, &humerus.1.triangles),
                            (&u, &h, &humerus.1.triangles),
                        ] {
                            let deep = overlap(a, b, faces);
                            assert!(deep < 0.0015, "{who} {name} {turn} {elbow} {deep}");
                        }
                        // The upper face of the radius keeps its distance from the humerus.
                        let near = |a: &[Point], b: &[Point]| {
                            a.iter()
                                .flat_map(|&p| b.iter().map(move |&q| dist(p, q)))
                                .fold(f64::INFINITY, f64::min)
                        };
                        seat.push(near(&r, &h) / size);
                    }
                }
                let [low, high] = seat
                    .iter()
                    .fold([f64::INFINITY, 0.], |[a, b]: [f64; 2], &x| {
                        [a.min(x), b.max(x)]
                    });
                assert!(high - low < 0.002 && high < 0.007, "{who} {name} {seat:?}");
            }
        }
    }

    #[test]
    fn a_turned_hand_takes_the_end_of_the_radius_along() {
        let atlas = Atlas::open(PACK).unwrap();
        let b = body("28y man 180cm 78kg");
        let bones = Bones {
            atlas: &atlas,
            fit: Registration::new(&b),
        };
        let (radius, mesh) = bones.part("RADIUS", "L");
        let rows = bones.fit.bind(radius, &mesh);
        let wrist = b.joints[54].head_m;
        let end = (0..rows.len())
            .min_by(|&i, &j| dist(rows[i].rest_m, wrist).total_cmp(&dist(rows[j].rest_m, wrist)))
            .unwrap();
        for turn in [-75., -30., 30., 80.] {
            let frame = b.pose(&stand(&[format!("left.pronate={turn}")])).unwrap();
            let at = bones.fit.pose(&rows, &frame).unwrap()[end];
            let hand = frame.transform(&b, 54, rows[end].rest_m);
            assert!(dist(at, hand) < 0.0025, "{turn} {}", dist(at, hand));
        }
    }

    /// Weight changes the flesh. The bones of one height stay as thick and as long.
    #[test]
    fn weight_does_not_change_the_bones_of_an_arm() {
        let atlas = Atlas::open(PACK).unwrap();
        let size = |who: &str, name: &str| {
            let b = body(who);
            let bones = Bones {
                atlas: &atlas,
                fit: Registration::new(&b),
            };
            let (part, mesh) = bones.part(name, "L");
            let rows = bones.fit.bind(part, &mesh);
            let volume: f64 = (mesh.triangles.iter())
                .map(|t| {
                    let [a, b, c] = t.map(|i| rows[i as usize].rest_m);
                    dot(a, cross(b, c)) / 6.
                })
                .sum();
            volume.cbrt()
        };
        for name in ["HUMERUS", "ULNA", "METACARPAL_3", "MIDDLE_PHALANX_2"] {
            let [usual, heavy] =
                ["28y man 178cm 78kg", "28y man 178cm 130kg"].map(|w| size(w, name));
            assert!((heavy / usual - 1.).abs() < 0.02, "{name} {usual} {heavy}");
            let tall = size("28y man 196cm 95kg", name);
            assert!(
                (1.06..1.14).contains(&(tall / usual)),
                "{name} {tall} {usual}"
            );
        }
    }
}
