//! Bring the pad of the thumb to a finger. The wrist and the arm stay where they are.
use crate::{
    Body, Error, Frame, Point, Pose, Result, Side, controls,
    hand::{Digits, ROOTS},
    linear::{Matrix, solve},
    math::*,
};
use serde::{Deserialize, Serialize};
use std::array::from_fn;

/// What the thumb closes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pinch {
    /// Pad of the index finger.
    Index,
    Middle,
    Ring,
    Little,
    /// Thumb side of the bent index finger, as when holding a key.
    Key,
}

impl Pinch {
    pub const ALL: [Self; 5] = [
        Self::Index,
        Self::Middle,
        Self::Ring,
        Self::Little,
        Self::Key,
    ];

    /// The finger that takes part, from 0 for the index.
    fn finger(self) -> usize {
        match self {
            Self::Index | Self::Key => 0,
            Self::Middle => 1,
            Self::Ring => 2,
            Self::Little => 3,
        }
    }

    /// Where the search starts, and what it stays close to. The thumb's sweep, lift, knuckle and
    /// end joint, then the three joints of the finger. An authored habit, not a measurement.
    fn habit(self) -> [f64; 7] {
        match self {
            Self::Index => [20., 14., 8., 6., 59., 47., 16.],
            Self::Middle => [23., 16., 9., 8., 62., 52., 18.],
            Self::Ring => [26., 16., 12., 10., 63., 54., 20.],
            Self::Little => [28., 14., 27., 17., 66., 55., 22.],
            Self::Key => [12., 6., 8., 14., 68., 67., 26.],
        }
    }
}

/// How the thumb meets a finger in one posed frame.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Touch {
    pub side: Side,
    pub pinch: Pinch,
    /// Where the skin of both digits comes closest, in the frame of the posed body.
    pub contact_m: Point,
    /// Smallest space between the skin of both digits. Below zero they overlap.
    pub gap_mm: f64,
    /// Between the middle of each pad and the contact, seen from the axis of the bone.
    pub thumb_off_centre_deg: f64,
    pub finger_off_centre_deg: f64,
}

/// The skin of one digit where it touches, as a sphere on the axis of its bone.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pad {
    /// Counted from the wrist.
    joint: usize,
    /// Head of that joint.
    rest: Point,
    centre: Point,
    facing: Point,
    radius: f64,
}

/// Overlap of the two spheres to start with, in lengths of the palm. The skin decides the rest.
const PRESS: f64 = 0.01;
/// Weight on pads that face each other, and on staying near the habit, for each degree, against
/// a hundredth of the palm in distance.
const FACE: f64 = 3.;
const STAY: f64 = 0.09;
/// Space left between the skins in millimetres, give or take half of it. At zero the triangles of
/// the two pads would cross.
const TOUCH_MM: f64 = 0.1;
/// Where the middle of each pad lies on its last bone.
const PAD_AT: [f64; 5] = [0.53, 0.58, 0.58, 0.58, 0.54];

/// What one hand touches with, in the bind posture.
#[derive(Debug)]
pub(crate) struct Touching {
    /// The thumb, the four fingers, and the thumb side of the index finger.
    pads: [Pad; 6],
    /// Vertices on the last two bones of the thumb and of each finger, with their normals.
    skin: [Vec<(usize, Point)>; 5],
}

/// Move a pad into the frame its joint has reached.
fn carry(pad: &Pad, (turned, head): (Q, Point)) -> (Point, Point) {
    (
        add(head, rot(turned, sub(pad.centre, pad.rest))),
        rot(turned, pad.facing),
    )
}

/// Bounded least squares on a handful of angles in degrees, with central differences.
fn settle<const N: usize>(
    rows: impl Fn(&[f64; N]) -> Vec<f64>,
    start: [f64; N],
    range: &[[f64; 2]; N],
) -> [f64; N] {
    let cost = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
    let clamp = |x: [f64; N]| from_fn(|k| x[k].clamp(range[k][0], range[k][1]));
    let mut x: [f64; N] = clamp(start);
    let mut now = rows(&x);
    let mut damping = 1e-3;
    for _ in 0..80 {
        let slopes: [Vec<f64>; N] = from_fn(|k| {
            let h = 1e-3;
            let at = |step: f64| {
                let mut y = x;
                y[k] += step;
                rows(&y)
            };
            let (up, down) = (at(h), at(-h));
            up.iter()
                .zip(&down)
                .map(|(a, b)| (a - b) / (2. * h))
                .collect()
        });
        let along = |k: usize| -> f64 { slopes[k].iter().zip(&now).map(|(a, b)| a * b).sum() };
        // An angle at its limit moves only when that leads back inside.
        let free: Vec<usize> = (0..N)
            .filter(|&k| {
                let pull = along(k);
                !(x[k] <= range[k][0] && pull > 0. || x[k] >= range[k][1] && pull < 0.)
            })
            .collect();
        let normal: Matrix = free
            .iter()
            .map(|&i| {
                free.iter()
                    .map(|&j| slopes[i].iter().zip(&slopes[j]).map(|(a, b)| a * b).sum())
                    .collect()
            })
            .collect();
        let before = cost(&now);
        let mut moved = 0.;
        while damping < 1e9 {
            let mut damped = normal.clone();
            for (i, row) in damped.iter_mut().enumerate() {
                row[i] += damping * (1e-6 + row[i]);
            }
            let rhs: Vec<f64> = free.iter().map(|&k| -along(k)).collect();
            if let Some(step) = solve(&damped, &rhs) {
                let mut next = x;
                for (&k, s) in free.iter().zip(&step) {
                    next[k] += s;
                }
                let next = clamp(next);
                let there = rows(&next);
                if cost(&there) < before {
                    moved = before - cost(&there);
                    (x, now) = (next, there);
                    damping = (damping * 0.2).max(1e-9);
                    break;
                }
            }
            damping *= 5.;
        }
        if moved <= 1e-12 * before {
            break;
        }
    }
    x
}

impl Body {
    fn measure_pads(&self, side: Side) -> Touching {
        let base = side.arm();
        let hand = self.hand_axes(side);
        let core = 0.02 * self.palm_length(side);
        let last = |k: usize| (ROOTS[k] + 2, PAD_AT[k]);
        let mut pads: [Pad; 6] = from_fn(|k| {
            let ((joint, at), facing) = match k {
                0 => (last(0), self.thumb_pad(side)),
                5 => ((ROOTS[1] + 1, 0.6), hand.radial),
                _ => (last(k), hand.palm),
            };
            let j = &self.joints[base + joint];
            let along = unit(sub(j.tail_m, j.head_m));
            Pad {
                joint: joint - 4,
                rest: j.head_m,
                centre: mix(j.head_m, j.tail_m, at),
                facing: unit(sub(facing, mul(along, dot(facing, along)))),
                radius: 0.,
            }
        });
        // The outermost skin in a narrow core under the middle of each pad.
        for (&v, row) in self.vertices.iter().zip(self.skin()) {
            for pad in &mut pads {
                if usize::from(row.joints[0]) == base + 4 + pad.joint {
                    let d = sub(v, pad.centre);
                    let out = dot(d, pad.facing);
                    if length(sub(d, mul(pad.facing, out))) < core {
                        pad.radius = pad.radius.max(out);
                    }
                }
            }
        }
        let normals = normals(&self.vertices, self.triangles());
        let skin = ROOTS.map(|root| {
            let end = base + root + 1..base + root + 3;
            (0..self.vertices.len())
                .filter(|&i| end.contains(&usize::from(self.skin()[i].joints[0])))
                .map(|i| (i, normals[i]))
                .collect()
        });
        Touching { pads, skin }
    }

    /// Joint, centre and radius of a few balls that fill the end of a digit.
    fn along_digit(&self, side: Side, pad: &Pad) -> [(usize, Point, f64); 4] {
        let first = side.arm() + 4;
        let at = |joint: usize, t: f64, size: f64| {
            let j = &self.joints[first + joint];
            (joint, mix(j.head_m, j.tail_m, t), size * pad.radius)
        };
        let i = pad.joint;
        [
            at(i, 0.8, 0.85),
            at(i, 0., 0.95),
            at(i - 1, 0.6, 1.),
            at(i - 1, 0.25, 1.),
        ]
    }

    fn touching(&self, side: Side) -> &Touching {
        let both = self
            .touching
            .get_or_init(|| [Side::Left, Side::Right].map(|s| self.measure_pads(s)));
        &both[usize::from(side == Side::Right)]
    }

    fn pads(&self, side: Side, pinch: Pinch) -> [&Pad; 2] {
        let all = &self.touching(side).pads;
        let finger = match pinch {
            Pinch::Key => 5,
            _ => 1 + pinch.finger(),
        };
        [&all[0], &all[finger]]
    }

    /// Where the thumb comes closest to the finger nearest to it, for joints counted from the
    /// wrist.
    pub(crate) fn pinch_point(&self, side: Side, place: impl Fn(usize) -> (Q, Point)) -> Point {
        let apart = |pinch: Pinch| {
            let [(a, r), (b, s)] = self
                .pads(side, pinch)
                .map(|p| (carry(p, place(p.joint)).0, p.radius));
            dist(a, b) - r - s
        };
        let nearest = Pinch::ALL
            .into_iter()
            .min_by(|&a, &b| apart(a).total_cmp(&apart(b)))
            .expect("a hand has fingers");
        self.skin_contact(side, nearest.finger(), place).0
    }

    /// Middle of the place where the skin of the thumb and of a finger comes closest, and the
    /// space between them there in metres. The space is negative where they overlap.
    fn skin_contact(
        &self,
        side: Side,
        finger: usize,
        place: impl Fn(usize) -> (Q, Point),
    ) -> (Point, f64) {
        let wrist = side.arm() + 4;
        // The last two bones move with no joint above the wrist.
        let blend = |i: usize, each: &dyn Fn(usize, Q, Point) -> Point| {
            let row = &self.skin()[i];
            let shares = row.joints.iter().zip(&row.weights);
            shares
                .filter(|(_, w)| **w > 0.)
                .fold([0.; 3], |sum, (&j, &w)| {
                    let j = usize::from(j);
                    let (turned, head) = place(j - wrist);
                    add(sum, mul(each(j, turned, head), w))
                })
        };
        let skin = &self.touching(side).skin;
        let [thumb, other] = [0, 1 + finger].map(|digit| -> Vec<(Point, usize, Point)> {
            let posed = |i: usize| {
                blend(i, &|j, turned, head| {
                    add(
                        head,
                        rot(turned, sub(self.vertices[i], self.joints[j].head_m)),
                    )
                })
            };
            skin[digit].iter().map(|&(i, n)| (posed(i), i, n)).collect()
        });
        // A coarse look at both digits finds the place, and a close look measures it.
        let (space, middle) = other
            .iter()
            .step_by(8)
            .flat_map(|q| {
                let from = |p: &(Point, usize, Point)| (dist(p.0, q.0), mix(p.0, q.0, 0.5));
                thumb.iter().step_by(8).map(from)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("every digit has skin");
        let palm = self.palm_length(side);
        let within = 0.5 * space + 0.08 * palm;
        let near: Vec<_> = thumb
            .iter()
            .filter(|p| dist(p.0, middle) < within)
            .collect();
        let pairs: Vec<(f64, f64, Point)> = other
            .iter()
            .filter(|q| dist(q.0, middle) < within)
            .filter_map(|q| {
                let p = near
                    .iter()
                    .min_by(|a, b| dist(a.0, q.0).total_cmp(&dist(b.0, q.0)))?;
                let out = blend(p.1, &|_, turned, _| rot(turned, p.2));
                let above = dot(sub(q.0, p.0), unit(out));
                Some((dist(p.0, q.0), above, mix(p.0, q.0, 0.5)))
            })
            .collect();
        let closest = pairs.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
        let pairs = pairs.iter().filter(|p| p.0 < closest + 0.03 * palm);
        let gap = pairs.clone().map(|p| p.1).fold(f64::INFINITY, f64::min);
        // Average over what is almost as close, so that the middle does not jump between vertices.
        let (sum, total) = pairs.fold(([0.; 3], 0.), |(sum, total), p| {
            let w = (1. - (p.1 - gap) / (0.01 * palm)).max(0.);
            (add(sum, mul(p.2, w)), total + w)
        });
        (mul(sum, 1. / total), gap)
    }

    /// Angles of the thumb and one finger that bring their pads together, and the millimetres
    /// left between them.
    fn close(
        &self,
        side: Side,
        pinch: Pinch,
        resting: Digits,
        range: &[[f64; 2]; 7],
    ) -> ([f64; 7], f64) {
        let pads = self.pads(side, pinch);
        // Work in hundredths of the palm, so one set of weights suits every size of hand.
        let unit_m = self.palm_length(side) / 100.;
        let radii = (pads[0].radius + pads[1].radius) / unit_m;
        // Balls along the last two bones of both digits, which may touch but not cross.
        let balls = pads.map(|p| self.along_digit(side, p));
        let bent = |x: &[f64; 7]| {
            let mut d = resting;
            d.thumb = [x[0], x[1], x[2], x[3]];
            d.fingers[pinch.finger()] = [x[4], x[5], x[6]];
            self.hand_alone(side, &d)
        };
        let meet = |x: &[f64; 7], press: f64| {
            let hand = bent(x);
            let [(a, n), (b, m)] = pads.map(|p| carry(p, hand[p.joint]));
            let between = sub(b, a);
            let [thumb, finger] = [0, 1].map(|i| {
                balls[i].map(|(joint, at, radius)| {
                    let (turned, head) = hand[joint];
                    let rest = self.joints[side.arm() + 4 + joint].head_m;
                    (add(head, rot(turned, sub(at, rest))), radius)
                })
            });
            let crossed: Vec<f64> = thumb
                .iter()
                .flat_map(|&(p, r)| finger.map(|(q, s)| (r + s - dist(p, q)) / unit_m))
                .map(|depth| (depth - press).max(0.))
                .collect();
            (length(between) / unit_m, unit(between), n, m, crossed)
        };
        let habit = pinch.habit();
        let rows = |x: &[f64; 7], press: f64, face: f64, stay: f64, near: &[f64; 7]| {
            let (far, line, n, m, crossed) = meet(x, press);
            let mut out = vec![2. * (far - radii + press)];
            out.extend(crossed.iter().map(|d| 2. * d));
            out.extend(sub(line, n).map(|v| face * v));
            out.extend(add(line, m).map(|v| face * v));
            out.extend(x.iter().zip(near).map(|(a, b)| stay * (a - b)));
            out
        };
        // Face the pads to each other first. Then close what is left with the distance alone.
        let mut press = 100. * PRESS;
        let faced = settle(|x| rows(x, press, FACE, STAY, &habit), habit, range);
        let mut closed = faced;
        let mut left_mm = f64::INFINITY;
        // Pads are flatter than spheres. Measure the skin and move by what is left.
        for _ in 0..8 {
            closed = settle(|x| rows(x, press, 0., 0.002, &faced), closed, range);
            let hand = bent(&closed);
            let gap = self.skin_contact(side, pinch.finger(), |k| hand[k]).1;
            left_mm = gap * 1000. - TOUCH_MM;
            if left_mm.abs() < 0.5 * TOUCH_MM {
                break;
            }
            press += left_mm / 1000. / unit_m;
        }
        (closed, left_mm)
    }

    /// Close the thumb on a finger. Only the joints of those two digits change, inside their
    /// limits. The other fingers keep the angles of `base`.
    pub fn pinch(&self, base: &Pose, side: Side, pinch: Pinch) -> Result<Pose> {
        base.validate()?;
        let finger = ["index", "middle", "ring", "little"][pinch.finger()];
        let keys: [String; 7] = [
            "thumb_across".into(),
            "thumb_lift".into(),
            "thumb.mcp".into(),
            "thumb.ip".into(),
            format!("{finger}.mcp"),
            format!("{finger}.pip"),
            format!("{finger}.dip"),
        ]
        .map(|k| format!("{}.{k}", side.name()));
        let mut range = [[0.; 2]; 7];
        for (r, key) in range.iter_mut().zip(&keys) {
            let c = controls()
                .iter()
                .find(|c| c.name == *key)
                .expect("every joint of the hand has a control");
            *r = [c.min_deg, c.max_deg];
        }
        let (closed, left_mm) = self.close(side, pinch, Digits::of(base, side), &range);
        if left_mm.abs() > 0.5 * TOUCH_MM {
            return Err(Error::new(
                "unreachable",
                format!(
                    "The {} thumb stops {left_mm:.1} mm away from the finger",
                    side.name()
                ),
                "Report this body. The digits of every fitted hand should meet.",
            ));
        }
        let mut pose = base.clone();
        for (key, angle) in keys.iter().zip(closed) {
            pose.set(key, angle)?;
        }
        Ok(pose)
    }

    /// Measure how the thumb meets a finger in a posed frame. It does not have to touch.
    pub fn touch(&self, frame: &Frame, side: Side, pinch: Pinch) -> Result<Touch> {
        frame.check(self)?;
        let place = |k: usize| {
            let i = side.arm() + 4 + k;
            (frame.world[i], frame.heads[i])
        };
        let [(a, n), (b, m)] = self.pads(side, pinch).map(|p| carry(p, place(p.joint)));
        let (contact_m, gap) = self.skin_contact(side, pinch.finger(), place);
        let off = |facing: Point, toward: Point| {
            length(cross(facing, toward))
                .atan2(dot(facing, toward))
                .to_degrees()
        };
        Ok(Touch {
            side,
            pinch,
            contact_m,
            gap_mm: gap * 1000.,
            thumb_off_centre_deg: off(n, sub(contact_m, a)),
            finger_off_centre_deg: off(m, sub(contact_m, b)),
        })
    }
}

#[cfg(test)]
#[path = "grip_tests.rs"]
mod tests;
