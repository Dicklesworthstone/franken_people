//! Inverse dynamics of an authored clip: the ground force it needs, where that force must
//! act, and the moments at the joints. This asks what a motion would require. It says
//! nothing about whether a person has the strength for it.
use crate::{
    Body, CONTACT_BAND_M, Clip, Easing, Error, Frame, MassModel, Point, Result, Segment, Side,
    Site, bounded,
    mass::{area, edge, hull, margin},
    math::*,
};
use serde::{Deserialize, Serialize};

pub const GRAVITY_M_S2: f64 = 9.80665;
/// Time step of the derivatives of a smooth clip, independent of the sampling rate.
const STEP_S: f64 = 0.001;
const UP: Point = [0., 0., 1.];

/// A point mass carried at the palm.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Carry {
    pub side: Side,
    pub mass_kg: f64,
}

/// What the ground does to one foot, like the reading of a force plate.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct FootLoad {
    pub side: Side,
    pub force_n: Point,
    /// Where the force acts, on the ground at z = 0.
    pub point_m: [f64; 2],
    /// Moment about the vertical at that point, by friction under the sole.
    pub twist_nm: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LoadSample {
    pub time_s: f64,
    /// Body and carried masses together.
    pub com_m: Point,
    /// Total external force that this motion needs.
    pub force_n: Point,
    /// Where a flat ground must push for the moments to balance. Absent while airborne.
    pub center_of_pressure_m: Option<[f64; 2]>,
    /// From that point to the edge of the contact outline. Negative outside it.
    pub margin_m: Option<f64>,
    /// Share of the vertical force on the left foot, by the lever rule between both feet.
    pub left_share: Option<f64>,
    /// The whole push, split by that share. Empty when no foot is down.
    pub feet: Vec<FootLoad>,
}

#[derive(Debug, Clone, Serialize)]
pub struct JointLoad {
    pub joint: String,
    pub peak_moment_nm: f64,
    pub time_s: f64,
    /// Moment from the proximal onto the distal part at the peak, in world axes.
    pub moment_nm: Point,
    pub peak_per_kg: f64,
    /// One contact carries this limb, so the value needs no assumed split between feet.
    pub determinate: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LoadReport {
    /// Only the source kinematics. The solver recomputes all loads.
    pub playback: crate::Playback,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub kind: &'static str,
    pub body_mass_kg: f64,
    pub carried: Vec<Carry>,
    pub samples: usize,
    pub peak_vertical_body_weights: f64,
    pub least_vertical_body_weights: f64,
    /// Horizontal over vertical force. The contact needs at least this friction.
    pub required_friction: f64,
    /// Smallest distance from the centre of pressure to the outline edge.
    pub least_margin_m: Option<f64>,
    /// Samples whose centre of pressure lies outside the feet. These need another contact,
    /// such as a seat or a rail.
    pub unsupported_samples: usize,
    /// Deepest sole skin below the ground. A sunken foot still counts as contact, so check
    /// this before trusting the split between feet.
    pub sole_penetration_m: f64,
    pub joints: Vec<JointLoad>,
    pub assumptions: [&'static str; 4],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<LoadSample>,
}

/// One rigid part at one instant.
#[derive(Clone, Copy)]
struct Motion {
    mass: f64,
    centre: Point,
    /// Force that produces its acceleration against gravity.
    force: Point,
    /// Rate of change of its spin.
    torque: Point,
}

/// Rotation vector from one orientation to another, in radians.
fn turn(from: Q, to: Q) -> Point {
    let q = compose(to, crate::rig::inverse(from));
    let sign = if q.w < 0. { -1. } else { 1. };
    let v = [q.x * sign, q.y * sign, q.z * sign];
    let s = length(v);
    if s < 1e-14 {
        return mul(v, 2.);
    }
    mul(v, 2. * s.atan2(q.w * sign) / s)
}

fn spin(part: &Segment, at: Q, omega: Point) -> Point {
    let local = rot(crate::rig::inverse(at), omega);
    let i = &part.inertia_kg_m2;
    rot(at, [dot(i[0], local), dot(i[1], local), dot(i[2], local)])
}

/// Segment indices in the mass model, by joint they hang from. Hanging parts have no
/// contact of their own, so their joint moments follow without assumptions.
const HANGING: [(&str, usize, &[usize]); 8] = [
    ("neck", 100, &[2]),
    ("waist", 43, &[1, 2, 3, 4, 5, 6, 7, 8]),
    ("left.shoulder", 50, &[3, 4, 5]),
    ("left.elbow", 52, &[4, 5]),
    ("left.wrist", 54, &[5]),
    ("right.shoulder", 76, &[6, 7, 8]),
    ("right.elbow", 78, &[7, 8]),
    ("right.wrist", 80, &[8]),
];
const STANDING: [(&str, usize, Side, &[usize]); 6] = [
    ("left.hip", 2, Side::Left, &[9, 10, 11]),
    ("left.knee", 4, Side::Left, &[10, 11]),
    ("left.ankle", 6, Side::Left, &[11]),
    ("right.hip", 22, Side::Right, &[12, 13, 14]),
    ("right.knee", 24, Side::Right, &[13, 14]),
    ("right.ankle", 26, Side::Right, &[14]),
];

pub(crate) struct Instant {
    parts: Vec<Motion>,
    pub(crate) frame: Frame,
}

/// What an instant asks of the ground, and what its legs ask of their joints.
pub(crate) struct Stance {
    force: Point,
    pushes: bool,
    cop: Option<[f64; 2]>,
    outline: Vec<[f64; 2]>,
    sunk: f64,
    share: Option<f64>,
    pub(crate) ground: Vec<FootLoad>,
    /// In the order of `STANDING`. Empty when nothing says how the feet share the push.
    pub(crate) legs: Vec<Point>,
    /// Only one foot is down, so nothing about the split is assumed.
    alone: bool,
}

pub(crate) struct Solver<'a> {
    body: &'a Body,
    clip: &'a Clip,
    model: MassModel,
    carried: &'a [Carry],
    soles: [Vec<usize>; 2],
    end: f64,
    /// Half the derivative stencil. Dense linear keys use their own spacing, because their
    /// velocity only changes at the keys.
    step: f64,
}

impl<'a> Solver<'a> {
    pub(crate) fn new(body: &'a Body, clip: &'a Clip, carried: &'a [Carry]) -> Result<Self> {
        Self::with(body, clip, carried, body.mass_model()?)
    }

    /// The same motion with other segment masses.
    pub(crate) fn with(
        body: &'a Body,
        clip: &'a Clip,
        carried: &'a [Carry],
        model: MassModel,
    ) -> Result<Self> {
        let end = clip.keys.last().map_or(0., |k| k.time_s);
        let sole = |sign: f64| {
            let all: Vec<usize> = (0..body.vertices.len())
                .filter(|&i| body.vertices[i][2] < 0.012 && body.vertices[i][0] * sign > 0.)
                .collect();
            let stride = (all.len() / 500).max(1);
            all.into_iter().step_by(stride).collect()
        };
        Ok(Self {
            body,
            clip,
            model,
            carried,
            soles: [sole(1.), sole(-1.)],
            end,
            step: if clip.easing == Easing::Linear {
                0.5 * end / (clip.keys.len() - 1) as f64
            } else {
                STEP_S
            },
        })
    }

    fn frame(&self, t: f64) -> Result<Frame> {
        // `instant` keeps its stencil inside the clip. The clamp only absorbs rounding.
        self.body
            .pose(&self.clip.resolve(self.body, t.clamp(0., self.end))?)
    }

    pub(crate) fn instant(&self, time: f64) -> Result<Instant> {
        // Keep the whole stencil inside the clip.
        let h = self.step;
        let t = if self.end > 4. * h {
            time.clamp(2. * h, self.end - 2. * h)
        } else {
            0.5 * self.end
        };
        let frames = [-2., -1., 0., 1., 2.]
            .into_iter()
            .map(|k| self.frame(t + k * h))
            .collect::<Result<Vec<_>>>()?;
        // Second derivative over the wide stencil.
        let force = |mass: f64, p: [Point; 3]| {
            let a = mul(add(sub(p[2], mul(p[1], 2.)), p[0]), 1. / (4. * h * h));
            mul(add(a, mul(UP, GRAVITY_M_S2)), mass)
        };
        let mut parts = Vec::with_capacity(self.model.segments.len() + self.carried.len());
        for s in &self.model.segments {
            let q = |i: usize| frames[i].world[s.carrier];
            let rate = |a: usize, b: usize| mul(turn(q(a), q(b)), 1. / (2. * h));
            let (before, after) = (spin(s, q(1), rate(0, 2)), spin(s, q(3), rate(2, 4)));
            let at = |i: usize| s.centre(self.body, &frames[i]);
            parts.push(Motion {
                mass: s.mass_kg,
                centre: at(2),
                force: force(s.mass_kg, [at(0), at(2), at(4)]),
                torque: mul(sub(after, before), 1. / (2. * h)),
            });
        }
        for c in self.carried {
            let at = |i: usize| self.body.hand_m(&frames[i], c.side, Site::Palm);
            parts.push(Motion {
                mass: c.mass_kg,
                centre: at(2)?,
                force: force(c.mass_kg, [at(0)?, at(2)?, at(4)?]),
                torque: [0.; 3],
            });
        }
        let [_, _, frame, _, _]: [Frame; 5] = frames
            .try_into()
            .map_err(|_| Error::new("internal", "Lost a stencil frame", "Report this clip."))?;
        Ok(Instant { parts, frame })
    }

    /// Skin of each foot that touches the ground at z = 0, and the deepest point below it.
    fn contacts(&self, frame: &Frame) -> ([Vec<[f64; 2]>; 2], f64) {
        let mut sunk = 0_f64;
        let feet = [0, 1].map(|k| {
            self.soles[k]
                .iter()
                .map(|&i| self.body.skin_point(frame, i))
                .filter(|p| p[2] <= CONTACT_BAND_M)
                .map(|p| {
                    sunk = sunk.max(-p[2]);
                    [p[0], p[1]]
                })
                .collect()
        });
        (feet, sunk)
    }

    /// How the feet share the push of one instant, and the moments at the joints of both legs.
    pub(crate) fn stance(&self, now: &Instant) -> Stance {
        let all: Vec<usize> = (0..now.parts.len()).collect();
        let force = now.parts.iter().fold([0.; 3], |s, p| add(s, p.force));
        let moment = needed(&now.parts, &all, [0.; 3]);
        let pushes = force[2] > 0.02 * self.model.mass_kg * GRAVITY_M_S2;
        // A flat contact supplies no moment about a horizontal axis at its own centre.
        let cop = pushes.then(|| [-moment[1] / force[2], moment[0] / force[2]]);
        let (feet, sunk) = self.contacts(&now.frame);
        let outline = hull(feet.iter().flatten().copied().collect());
        // The lever rule along the line between both contact patches.
        let share = cop.and_then(|p| match (feet[0].is_empty(), feet[1].is_empty()) {
            (true, true) => None,
            (false, true) => Some(1.),
            (true, false) => Some(0.),
            (false, false) => {
                let (l, r) = (centroid(&feet[0]), centroid(&feet[1]));
                let d = [l[0] - r[0], l[1] - r[1]];
                let along = (p[0] - r[0]) * d[0] + (p[1] - r[1]) * d[1];
                Some((along / (d[0] * d[0] + d[1] * d[1])).clamp(0., 1.))
            }
        });
        let (mut ground, mut legs) = (Vec::new(), Vec::with_capacity(6));
        if let (Some(p), Some(left)) = (cop, share) {
            // The ground also resists turning. Without this the moments of a standing leg
            // do not balance the trunk above it.
            let twist = moment[2] - (p[0] * force[1] - p[1] * force[0]);
            for (side, part) in [(Side::Left, left), (Side::Right, 1. - left)] {
                if part <= 0. {
                    continue;
                }
                // Each foot takes its share at a point with the same offset from its
                // own patch, so the two pushes add up to the whole.
                let point_m = if part >= 1. {
                    p
                } else {
                    let (l, r) = (centroid(&feet[0]), centroid(&feet[1]));
                    let mean = [0, 1].map(|c| left * l[c] + (1. - left) * r[c]);
                    let own = if side == Side::Left { l } else { r };
                    [0, 1].map(|c| own[c] + p[c] - mean[c])
                };
                ground.push(FootLoad {
                    side,
                    force_n: mul(force, part),
                    point_m,
                    twist_nm: part * twist,
                });
            }
            for (_, joint, foot, segments) in &STANDING {
                let at = now.frame.heads[*joint];
                let mut m = needed(&now.parts, segments, at);
                for g in ground.iter().filter(|g| g.side == *foot) {
                    let lever = sub([g.point_m[0], g.point_m[1], 0.], at);
                    m = sub(m, add(cross(lever, g.force_n), [0., 0., g.twist_nm]));
                }
                legs.push(m);
            }
        }
        Stance {
            force,
            pushes,
            cop,
            outline,
            sunk,
            share,
            ground,
            legs,
            // With both feet down even an all-or-nothing split is an assumption.
            alone: feet[0].is_empty() != feet[1].is_empty(),
        }
    }

    /// Carried parts that belong to a set of segments.
    fn members(&self, segments: &[usize]) -> Vec<usize> {
        let extra = self.carried.iter().enumerate().filter_map(|(k, c)| {
            let hand = if c.side == Side::Left { 5 } else { 8 };
            segments
                .contains(&hand)
                .then_some(self.model.segments.len() + k)
        });
        segments.iter().copied().chain(extra).collect()
    }
}

/// Moment about `at` that a set of parts needs, beyond any contact on them.
fn needed(parts: &[Motion], members: &[usize], at: Point) -> Point {
    members.iter().fold([0.; 3], |sum, &i| {
        let m = &parts[i];
        add(sum, add(cross(sub(m.centre, at), m.force), m.torque))
    })
}

/// Area centroid of an outline, which does not depend on how the sole is meshed.
fn centroid(points: &[[f64; 2]]) -> [f64; 2] {
    let h = hull(points.to_vec());
    let whole = area(&h);
    if whole < 1e-9 {
        let n = h.len().max(1) as f64;
        return [0, 1].map(|k| h.iter().map(|p| p[k]).sum::<f64>() / n);
    }
    [0, 1].map(|k| {
        (0..h.len())
            .map(|i| {
                let (a, b) = (h[i], h[(i + 1) % h.len()]);
                (a[k] + b[k]) * (a[0] * b[1] - a[1] * b[0])
            })
            .sum::<f64>()
            / (6. * whole)
    })
}

/// Vertical force and the centre of pressure it needs on a level ground at z = 0.
fn pressure(parts: &[Motion]) -> (f64, [f64; 2]) {
    let all: Vec<usize> = (0..parts.len()).collect();
    let (up, m) = (
        parts.iter().map(|p| p.force[2]).sum::<f64>(),
        needed(parts, &all, [0.; 3]),
    );
    (up, [-m[1] / up, m[0] / up])
}

impl Body {
    /// How far the centre of pressure that each instant needs lies from the feet, as a
    /// vector towards the nearest point of their outline shrunk to `keep`. None in flight.
    pub(crate) fn support_gaps(
        &self,
        clip: &Clip,
        times: &[f64],
        keep: f64,
    ) -> Result<Vec<Option<[f64; 2]>>> {
        let solver = Solver::new(self, clip, &[])?;
        times
            .iter()
            .map(|&t| {
                let now = solver.instant(t)?;
                let (up, p) = pressure(&now.parts);
                let feet = solver.contacts(&now.frame).0.concat();
                let c = centroid(&feet);
                let inner: Vec<_> = hull(feet)
                    .into_iter()
                    .map(|q| [0, 1].map(|k| c[k] + keep * (q[k] - c[k])))
                    .collect();
                Ok(edge(&inner, p).filter(|_| up > 0.).map(|(q, m)| {
                    if m >= 0. {
                        [0.; 2]
                    } else {
                        [q[0] - p[0], q[1] - p[1]]
                    }
                }))
            })
            .collect()
    }

    /// Loads needed to perform a clip on a level ground at z = 0.
    pub fn loads(
        &self,
        clip: &Clip,
        fps: u32,
        carried: &[Carry],
        mut checkpoint: impl FnMut() -> Result<()>,
    ) -> Result<LoadReport> {
        clip.validate()?;
        bounded("fps", f64::from(fps), 1., 240.)?;
        for c in carried {
            bounded("carry_kg", c.mass_kg, 0., 200.)?;
        }
        if carried.len() > 2 || (carried.len() == 2 && carried[0].side == carried[1].side) {
            return Err(Error::new(
                "invalid_load",
                "Give at most one carried mass for each hand",
                "Use --carry left=5 --carry right=5.",
            ));
        }
        if clip.keys.iter().any(|k| k.pose.rotation_xyzw.is_some()) {
            return Err(Error::new(
                "outside_model",
                "Loads count only the ground under the feet, and this clip turns the whole body",
                "Leave out rotation_xyzw. For a fall, read the report of fp-mbd --fall.",
            ));
        }
        let end = clip.keys.last().map_or(0., |k| k.time_s);
        if clip.easing == Easing::Linear
            && clip
                .keys
                .windows(2)
                .any(|k| k[1].time_s - k[0].time_s > 0.05)
        {
            return Err(Error::new(
                "invalid_clip",
                "Linear keys further than 50 ms apart have no usable acceleration",
                "Use smooth easing or denser keys.",
            ));
        }
        let solver = Solver::new(self, clip, carried)?;
        let count = ((end * f64::from(fps) - 1e-9).ceil() as usize).max(1);
        if count >= crate::MAX_SAMPLES {
            return Err(Error::new(
                "too_many_frames",
                format!("Loads take at most {} samples", crate::MAX_SAMPLES),
                "Lower fps or shorten the clip.",
            ));
        }
        let weight = solver.model.mass_kg * GRAVITY_M_S2;
        let names = HANGING
            .iter()
            .map(|h| (h.0, h.1))
            .chain(STANDING.iter().map(|s| (s.0, s.1)));
        let mut joints: Vec<JointLoad> = names
            .map(|(name, _)| JointLoad {
                joint: name.into(),
                peak_moment_nm: 0.,
                time_s: 0.,
                moment_nm: [0.; 3],
                peak_per_kg: 0.,
                determinate: true,
            })
            .collect();
        let mut history = Vec::with_capacity(count + 1);
        let (mut friction, mut least) = (0_f64, None::<f64>);
        let (mut unsupported, mut sunk) = (0, 0_f64);
        for i in 0..=count {
            checkpoint()?;
            let time = end * i as f64 / count as f64;
            let now = solver.instant(time)?;
            let mass: f64 = now.parts.iter().map(|p| p.mass).sum();
            let com = mul(
                now.parts
                    .iter()
                    .fold([0.; 3], |s, p| add(s, mul(p.centre, p.mass))),
                1. / mass,
            );
            let on = solver.stance(&now);
            let force = on.force;
            sunk = sunk.max(on.sunk);
            let gap = on.cop.and_then(|p| margin(&on.outline, p));
            if on.pushes {
                friction = friction.max(force[0].hypot(force[1]) / force[2]);
                if gap.is_none_or(|m| m < 0.) {
                    unsupported += 1;
                }
            }
            if let Some(m) = gap {
                least = Some(least.map_or(m, |old| old.min(m)));
            }
            let mut record = |k: usize, m: Point, determinate: bool| {
                let size = length(m);
                if size > joints[k].peak_moment_nm {
                    joints[k].peak_moment_nm = size;
                    joints[k].time_s = time;
                    joints[k].moment_nm = m;
                    joints[k].determinate = determinate;
                }
            };
            for (k, (_, joint, segments)) in HANGING.iter().enumerate() {
                let at = now.frame.heads[*joint];
                record(k, needed(&now.parts, &solver.members(segments), at), true);
            }
            for (k, m) in on.legs.iter().enumerate() {
                record(HANGING.len() + k, *m, on.alone);
            }
            history.push(LoadSample {
                time_s: time,
                com_m: com,
                force_n: force,
                center_of_pressure_m: on.cop,
                margin_m: gap,
                left_share: on.share,
                feet: on.ground,
            });
        }
        for j in &mut joints {
            j.peak_per_kg = j.peak_moment_nm / solver.model.mass_kg;
        }
        let vertical = |pick: fn(f64, f64) -> f64, start: f64| {
            history.iter().fold(start, |m, s| pick(m, s.force_n[2])) / weight
        };
        Ok(LoadReport {
            playback: clip.playback(self, fps, history.len(), end, "uniform_load_samples")?,
            note: clip.note.clone(),
            kind: "inverse_dynamics_of_authored_motion",
            body_mass_kg: solver.model.mass_kg,
            carried: carried.to_vec(),
            samples: history.len(),
            peak_vertical_body_weights: vertical(f64::max, f64::NEG_INFINITY),
            least_vertical_body_weights: vertical(f64::min, f64::INFINITY),
            required_friction: friction,
            least_margin_m: least,
            unsupported_samples: unsupported,
            sole_penetration_m: sunk,
            joints,
            assumptions: [
                "Fifteen rigid segments of uniform density",
                "Only the feet touch a level ground at z = 0",
                "With both feet down the push and its twist split by the lever rule, with no squeeze between them",
                if clip.easing == Easing::Linear {
                    "Frame-by-frame keys limit the accuracy of accelerations"
                } else {
                    "Accelerations come from the continuous clip, not from its frames"
                },
            ],
            history,
        })
    }
}

#[cfg(test)]
#[path = "loads_tests.rs"]
mod tests;
