//! A level, steady walk solved for one body. Each foot lands on its heel, stays flat, then
//! rolls over the toe joints, so contact points stay fixed while the pelvis travels forward.
//! The pelvis turns with the leading leg and drops on the swinging side. The chest turns
//! against it and stays level.
use crate::{
    Body, Clip, Easing, Error, Key, Point, Pose, Result, Side, Support, bounded,
    math::*,
    rig::{inverse, product},
};
use serde::Serialize;
use std::f64::consts::TAU;

const X: Point = [1., 0., 0.];
const Y: Point = [0., 1., 0.];
const Z: Point = [0., 0., 1.];
const G: f64 = 9.80665;

/// Fractions of one stride, measured from heel strike.
const STANCE: f64 = 0.62;
const FLAT_FROM: f64 = 0.08;
const HEEL_OFF: f64 = 0.35;
const MIDSTANCE: f64 = 0.265;
const STRIKE_PITCH: f64 = -17.;
const LIFT_PITCH: f64 = 49.;

/// Turn and drop of the pelvis and turn of the chest to either side at a comfortable speed.
const PELVIS_TURN: f64 = 5.;
const PELVIS_DROP: f64 = 4.;
const CHEST_TURN: f64 = 3.5;
/// The pelvis drops furthest just after the other foot leaves the ground.
const DROP_PHASE: f64 = 0.16;

/// Harmonics of the stride in the pelvis shift, and rounds of correction.
const HARMONICS: usize = 13;
const PASSES: usize = 12;

#[derive(Debug, Clone, Serialize)]
pub struct Gait {
    pub speed_m_s: f64,
    pub step_length_m: f64,
    pub cadence_steps_min: f64,
    pub stride_s: f64,
    /// Speed squared over leg length times gravity. Walking gives way to running near 0.5.
    pub froude: f64,
    pub pelvis_rise_m: f64,
    /// How far the pelvis rides below its standing height at the highest point.
    pub pelvis_drop_m: f64,
}

struct Leg {
    side: Side,
    hip: Point,
    /// Hip to knee and knee to ankle at rest.
    thigh: Point,
    shank: Point,
    ankle: Point,
    heel: Point,
    toe: Point,
}

struct Foot {
    /// Ankle position and pitch in degrees. Positive pitch lifts the heel.
    ankle: Point,
    pitch: f64,
    /// The toes stay flat on the ground while the heel rises.
    toes: f64,
}

fn ease(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// Cubic with chosen end values and end slopes over a unit interval.
fn hermite(x: f64, a: f64, b: f64, da: f64, db: f64) -> f64 {
    let (x2, x3) = (x * x, x * x * x);
    a * (2. * x3 - 3. * x2 + 1.)
        + b * (3. * x2 - 2. * x3)
        + da * (x3 - 2. * x2 + x)
        + db * (x3 - x2)
}

/// Piecewise cubic through (position, value, slope) knots.
fn curve(x: f64, knots: &[(f64, f64, f64)]) -> f64 {
    let i = knots
        .iter()
        .rposition(|k| k.0 <= x)
        .unwrap_or(0)
        .min(knots.len() - 2);
    let ((x0, a, da), (x1, b, db)) = (knots[i], knots[i + 1]);
    let w = x1 - x0;
    hermite((x - x0) / w, a, b, da * w, db * w)
}

struct Walk {
    /// Hip to ankle length, used to scale the swing.
    length: f64,
    /// Size of the swinging motions. One at a comfortable speed.
    vigour: f64,
    /// Point that the pelvis turns about.
    pivot: Point,
    legs: [Leg; 2],
    speed: f64,
    stride: f64,
    rise: f64,
    /// Pelvis height below the standing pose at the middle of its rise.
    level: f64,
    /// Sideways and forward shifts that repeat every stride, as cosine and sine terms.
    drift: Vec<[[f64; 2]; 2]>,
}

impl Walk {
    /// Phase of one foot and the index of its current stride.
    fn phase(&self, side: usize, t: f64) -> (f64, f64) {
        let cycle = t / self.stride + 0.5 * side as f64;
        (cycle - cycle.floor(), cycle.floor() - 0.5 * side as f64)
    }

    fn planted(&self, leg: &Leg, stride: f64, p: f64) -> Foot {
        // Forward is -Y. The pelvis passes over the flat ankle at midstance.
        let travel = self.speed * self.stride * (stride + MIDSTANCE);
        let shift = |v: Point| add(v, [0., -travel, 0.]);
        let (pitch, pivot) = if p < FLAT_FROM {
            (STRIKE_PITCH * (1. - ease(p / FLAT_FROM)), leg.heel)
        } else if p < HEEL_OFF {
            (0., leg.toe)
        } else {
            let x = (p - HEEL_OFF) / (STANCE - HEEL_OFF);
            (LIFT_PITCH * x * x * (2. - x), leg.toe)
        };
        let mut ankle = shift(add(pivot, rot(axis(X, pitch), sub(leg.ankle, pivot))));
        // The rounded ball and toe pads ride slightly under the joint they turn about.
        ankle[2] += 0.004 * self.length * pitch.max(0.) / LIFT_PITCH;
        Foot {
            ankle,
            pitch,
            toes: pitch.max(0.),
        }
    }

    fn foot(&self, side: usize, t: f64) -> Foot {
        let leg = &self.legs[side];
        let (p, stride) = self.phase(side, t);
        if p <= STANCE {
            return self.planted(leg, stride, p);
        }
        let h = 1e-4;
        let (a, before) = (
            self.planted(leg, stride, STANCE),
            self.planted(leg, stride, STANCE - h),
        );
        let (b, after) = (
            self.planted(leg, stride + 1., 0.),
            self.planted(leg, stride + 1., h),
        );
        let x = (p - STANCE) / (1. - STANCE);
        let span = (1. - STANCE) / h;
        // Match position and velocity with the stance at both ends.
        let join = |a: f64, before: f64, b: f64, after: f64| {
            hermite(x, a, b, (a - before) * span, (after - b) * span)
        };
        let mut ankle = [0; 3].map(|_| 0.);
        for (k, v) in ankle.iter_mut().enumerate() {
            *v = join(a.ankle[k], before.ankle[k], b.ankle[k], after.ankle[k]);
        }
        // The heel keeps rising after the toe leaves, then the foot skims forward.
        let rest = leg.ankle[2];
        ankle[2] = curve(
            x,
            &[
                (0., a.ankle[2], (a.ankle[2] - before.ankle[2]) * span),
                (0.22, a.ankle[2] + 0.044 * self.length, 0.),
                (0.66, rest + 0.036 * self.length, -0.05 * self.length),
                (1., b.ankle[2], (after.ankle[2] - b.ankle[2]) * span),
            ],
        );
        let pitch = curve(
            x,
            &[
                (0., a.pitch, (a.pitch - before.pitch) * span),
                (0.27, 0.76 * LIFT_PITCH, -150.),
                (0.58, 2., -75.),
                (1., b.pitch, 0.),
            ],
        );
        Foot {
            ankle,
            pitch,
            toes: pitch.clamp(0., 55.) * (1. - ease((x - 0.04) / 0.4)),
        }
    }

    /// Turn to the left and drop of the left hip, in degrees. Side zero is the left, and its
    /// heel lands at time zero with that hip forward.
    fn pelvis(&self, t: f64) -> [f64; 2] {
        let at = t / self.stride;
        [
            -PELVIS_TURN * self.vigour * (TAU * at).cos(),
            -PELVIS_DROP * self.vigour * (TAU * (at - DROP_PHASE)).cos(),
        ]
    }

    fn tilt(&self, t: f64) -> Q {
        let [turn, drop] = self.pelvis(t);
        product(&[axis(Z, turn), axis(Y, drop)])
    }

    fn hip(&self, leg: &Leg, t: f64, root: Point) -> Point {
        let arm = rot(self.tilt(t), sub(leg.hip, self.pivot));
        add(add(self.pivot, root), arm)
    }

    /// Highest pelvis position at which both legs still reach their ankles.
    fn ceiling(&self, t: f64, root: Point) -> f64 {
        [0, 1]
            .into_iter()
            .map(|i| {
                let leg = &self.legs[i];
                let ankle = self.foot(i, t).ankle;
                let hip = self.hip(leg, t, root);
                let (dx, dy) = (ankle[0] - hip[0], ankle[1] - hip[1]);
                // A few degrees of knee flexion remain at full extension.
                let bent = add(leg.thigh, rot(axis(X, 5.), leg.shank));
                ankle[2] + (dot(bent, bent) - dx * dx - dy * dy).max(0.).sqrt() - hip[2]
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// Solve hip flexion, abduction, knee and ankle for one foot target.
    fn leg(&self, side: usize, t: f64, root: Point, pose: &mut Pose) -> Result<()> {
        let name = self.legs[side].side.name();
        for (key, value) in ["hip", "hip_out", "knee", "ankle", "toes", "turnout"]
            .into_iter()
            .zip(self.angles(side, t, root)?)
        {
            pose.set(&format!("{name}.{key}"), value).map_err(|mut e| {
                e.message = format!("At {:.2} m/s. {}", self.speed, e.message);
                e.hint = "Lower --speed for this build.".into();
                e
            })?;
        }
        Ok(())
    }

    /// Hip flexion, abduction, knee, ankle, toe and turnout angles in degrees. The hip turns
    /// against the pelvis so that the foot keeps pointing ahead.
    fn angles(&self, side: usize, t: f64, root: Point) -> Result<[f64; 6]> {
        let leg = &self.legs[side];
        let foot = self.foot(side, t);
        let pelvis = self.tilt(t);
        let reach = rot(inverse(pelvis), sub(foot.ankle, self.hip(leg, t, root)));
        let s = leg.side.sign();
        let (mut turnout, mut lift) = (0., 0.);
        let mut out = [0.; 6];
        // The heading and the slope of the foot barely affect each other, so this settles fast.
        for _ in 0..6 {
            let [flex, open, knee] = Self::reach(leg, rot(axis(Z, -s * turnout), reach))?;
            let ankle = knee - flex - foot.pitch + lift;
            out = [flex, open, knee, ankle, foot.toes, turnout];
            let ahead = rot(
                product(&[
                    pelvis,
                    axis(Z, s * turnout),
                    axis(X, -flex),
                    axis(Y, -s * open),
                    axis(X, knee - ankle),
                ]),
                [0., -1., 0.],
            );
            turnout -= s * ahead[0].atan2(-ahead[1]).to_degrees();
            lift += (-ahead[2]).clamp(-1., 1.).asin().to_degrees() - foot.pitch;
        }
        Ok(out)
    }

    /// Hip flexion, abduction and knee flexion that put the ankle at a point seen from the hip.
    fn reach(leg: &Leg, target: Point) -> Result<[f64; 3]> {
        let (a, b) = (leg.thigh, leg.shank);
        // Knee flexion that sets the hip to ankle distance.
        let c = 0.5 * (dot(target, target) - dot(a, a) - dot(b, b)) - a[0] * b[0];
        let (u, v) = (a[1] * b[1] + a[2] * b[2], a[2] * b[1] - a[1] * b[2]);
        let ratio = c / u.hypot(v);
        if ratio > 1. {
            return Err(Error::new(
                "unreachable",
                "The leg is too short for this step",
                "Lower --speed.",
            ));
        }
        let knee = v.atan2(u) + ratio.clamp(-1., 1.).acos();
        let knee = if knee.to_degrees() < 0. {
            0.
        } else {
            knee.to_degrees()
        };
        let w = add(a, rot(axis(X, knee), b));
        let r = w[0].hypot(w[2]);
        let base = w[2].atan2(w[0]);
        let open = (target[0] / r).clamp(-1., 1.).acos();
        // Two rotations about Y share this sideways offset. Keep the small one.
        let wrap = |x: f64| x - TAU * (x / TAU).round();
        let (one, two) = (wrap(base + open), wrap(base - open));
        let tilt = if one.abs() < two.abs() { one } else { two };
        let after = rot(axis(Y, tilt.to_degrees()), w);
        let flex = wrap(after[2].atan2(after[1]) - target[2].atan2(target[1])).to_degrees();
        Ok([flex, -leg.side.sign() * tilt.to_degrees(), knee])
    }

    /// Least hip flexion over one stride, which is the most extension.
    fn extension(&self) -> Result<f64> {
        let grid = 96;
        let mut least = f64::INFINITY;
        for i in 0..grid {
            let t = self.stride * f64::from(i) / f64::from(grid);
            let mut at = self.root(t);
            at[2] = self.level + self.bob(t);
            for side in [0, 1] {
                least = least.min(self.angles(side, t, at)?[0]);
            }
        }
        Ok(least)
    }

    /// A pelvis carried forward soon runs the trailing hip out of extension. Move it back far
    /// enough to keep a degree in hand.
    fn keep_hips_in_range(&mut self) -> Result<()> {
        let floor = crate::pose::controls()
            .iter()
            .find(|c| c.name == "left.hip")
            .map_or(-20., |c| c.min_deg)
            + 1.;
        for _ in 0..4 {
            let short = floor - self.extension()?;
            if short <= 0. {
                break;
            }
            // About one leg length of lever turns the thigh.
            self.drift[0][0][1] += 1.2 * short.to_radians() * self.length;
            self.settle();
        }
        Ok(())
    }

    fn sway(&self, t: f64) -> f64 {
        // Lean over the standing foot. Side zero is the left, on +X.
        let width = 0.5 * (self.legs[0].ankle[0] - self.legs[1].ankle[0]);
        0.3 * width * (TAU * (t / self.stride - MIDSTANCE)).cos()
    }

    fn bob(&self, t: f64) -> f64 {
        0.5 * self.rise * (2. * TAU * (t / self.stride - MIDSTANCE)).cos()
    }

    /// Pelvis shift at one time, without the rise.
    fn root(&self, t: f64) -> Point {
        let mut at = [self.sway(t), -self.speed * t, 0.];
        for (k, [c, s]) in self.drift.iter().enumerate() {
            let (sin, cos) = (TAU * k as f64 * t / self.stride).sin_cos();
            at[0] += c[0] * cos + s[0] * sin;
            at[1] += c[1] * cos + s[1] * sin;
        }
        at
    }

    /// Keep the smooth rise under the height that both legs can reach.
    fn settle(&mut self) {
        let grid = 240;
        self.level = (0..grid)
            .map(|i| {
                let t = self.stride * f64::from(i) / f64::from(grid);
                self.ceiling(t, self.root(t)) - self.bob(t)
            })
            .fold(0., f64::min);
    }

    fn pose(&self, t: f64, froude: f64) -> Result<Pose> {
        let swing = 19. * self.vigour;
        let mut at = self.root(t);
        at[2] = self.level + self.bob(t);
        let mut pose = Pose::preset("stand")?;
        pose.support = Support::Free;
        pose.translation_m = at;
        for (side, leg) in self.legs.iter().enumerate() {
            self.leg(side, t, at, &mut pose)?;
            // Each arm swings with the opposite leg. The elbow follows a little later.
            let turn = TAU * (t / self.stride + 0.5 * side as f64);
            let name = leg.side.name();
            for (key, value) in [
                ("shoulder", 3. - swing * turn.cos()),
                ("elbow", 24. - 0.45 * swing * (turn - 0.35).cos()),
                // Less than this and the relaxed thumb of a small hand brushes the thigh.
                ("abduct", 11.),
            ] {
                pose.set(&format!("{name}.{key}"), value)?;
            }
            // Loose fingers trail the arm.
            pose.rest_hand(name, -0.2 * swing * (turn - 0.8).cos())?;
        }
        let [turn, drop] = self.pelvis(t);
        let chest = CHEST_TURN * self.vigour * (TAU * t / self.stride).cos();
        for (key, value) in [
            ("pelvis_turn", turn),
            ("pelvis_list", drop),
            ("twist", chest - turn),
            ("gaze", -chest),
            ("lean", -drop),
        ] {
            pose.set(key, value)?;
        }
        pose.set("spine", 2. + 2. * froude)?;
        Ok(pose)
    }

    fn clip(&self, times: impl Iterator<Item = f64>, froude: f64) -> Result<Clip> {
        let clip = Clip {
            keys: times
                .map(|time_s| {
                    Ok(Key {
                        time_s,
                        pose: self.pose(time_s, froude)?,
                    })
                })
                .collect::<Result<_>>()?,
            easing: Easing::Linear,
            ..Clip::default()
        };
        clip.validate()?;
        Ok(clip)
    }

    /// Shift the pelvis, stride by stride, until the ground can supply the push that the
    /// motion needs. The feet stay planted, so a shift also swings the legs. Each pass
    /// measures the whole body again rather than predicting its answer.
    fn steady(&mut self, body: &Body, froude: f64) -> Result<()> {
        const GRID: usize = 96;
        let step = self.stride / GRID as f64;
        let times: Vec<f64> = (1..=GRID).map(|i| i as f64 * step).collect();
        // Keep the pass that needed the least help from outside the feet. The correction can
        // overshoot from side to side on short, fast strides.
        let mut best = (f64::INFINITY, self.drift.clone());
        for _ in 0..PASSES {
            self.settle();
            // Stop where a correction would leave the joint ranges. The walk keeps its
            // best pass, and Clip::walk backs off further if it must.
            let clip = match self
                .keep_hips_in_range()
                .and_then(|()| self.clip((0..GRID + 2).map(|i| i as f64 * step), froude))
            {
                Ok(clip) => clip,
                Err(e) if matches!(e.code.as_str(), "joint_limit" | "unreachable") => break,
                Err(e) => return Err(e),
            };
            let gaps = body.support_gaps(&clip, &times, 0.7)?;
            let miss: f64 = gaps
                .iter()
                .flatten()
                .map(|g| g[0] * g[0] + g[1] * g[1])
                .sum();
            if miss < best.0 {
                best = (miss, self.drift.clone());
            }
            for (k, terms) in self.drift.iter_mut().enumerate() {
                let w = TAU * k as f64 / self.stride;
                // Damp the faster terms, which the planted legs pass on less directly.
                let gain = if k == 0 { 1. } else { 2. }
                    / GRID as f64
                    / (1. + 1.2 * self.length / G * w * w);
                for (&t, gap) in times.iter().zip(&gaps) {
                    let (sin, cos) = (w * t).sin_cos();
                    for (axis, e) in gap.unwrap_or_default().into_iter().enumerate() {
                        terms[0][axis] += gain * e * cos;
                        terms[1][axis] += gain * e * sin;
                    }
                }
            }
        }
        self.drift = best.1;
        self.settle();
        Ok(())
    }
}

impl Body {
    /// Lowest skin behind the ankle, where the heel meets the ground.
    fn heel(&self, side: Side) -> Point {
        let i = if side == Side::Left { 6 } else { 26 };
        let ankle = self.joints[i].head_m;
        let floor = self
            .vertices
            .iter()
            .filter(|v| v[0] * side.sign() > 0. && v[2] < 0.004)
            .filter(|v| v[1] > ankle[1])
            .map(|v| v[1])
            .fold(ankle[1], f64::max);
        [ankle[0], floor, 0.]
    }
}

impl Clip {
    /// Build a walk for one fitted body. Keys fall on the frame grid, so every exported
    /// frame is an exact solution. The clip starts and ends in stride.
    pub fn walk(
        body: &Body,
        speed_m_s: Option<f64>,
        seconds: f64,
        fps: u32,
    ) -> Result<(Self, Gait)> {
        bounded("duration_s", seconds, 0.1, 120.)?;
        bounded("fps", f64::from(fps), 1., 240.)?;
        let leg = body.report().leg_length_m;
        // The comfortable speed for an adult leg is near a Froude number of 0.18.
        let speed = speed_m_s.unwrap_or_else(|| (0.18 * G * leg).sqrt());
        bounded("speed_m_s", speed, 0.2, 3.)?;
        let froude = speed * speed / (G * leg);
        let step = 1.04 * leg * (speed / (G * leg).sqrt()).powf(0.42);
        let stride = 2. * step / speed;
        let count = (seconds * f64::from(fps) - 1e-9).ceil().max(1.) as usize;
        if count + 1 > crate::MAX_KEYS {
            return Err(Error::new(
                "too_many_frames",
                format!(
                    "A walk needs one key per frame. {} exceeds {}",
                    count + 1,
                    crate::MAX_KEYS
                ),
                "Lower --fps or --seconds. For example, 10 s at 24 fps fits.",
            ));
        }
        let legs = [(Side::Left, 2), (Side::Right, 22)].map(|(side, hip)| {
            let at = |i: usize| body.joints[hip + i].head_m;
            Leg {
                side,
                hip: at(0),
                thigh: sub(at(2), at(0)),
                shank: sub(at(4), at(2)),
                ankle: at(4),
                heel: body.heel(side),
                toe: at(5),
            }
        });
        // Two smooth rises per stride.
        let rise = 0.62 * step * step / (8. * leg);
        let mut walk = Walk {
            length: leg,
            vigour: (froude / 0.18).sqrt().clamp(0.3, 1.5),
            pivot: body.joints[0].head_m,
            legs,
            speed,
            stride,
            rise,
            level: 0.,
            drift: vec![[[0.; 2]; 2]; HARMONICS],
        };
        walk.steady(body, froude)?;
        let times = || {
            (0..=count).map(move |i| {
                if i == count {
                    seconds
                } else {
                    i as f64 / f64::from(fps)
                }
            })
        };
        // A key between the samples of the correction can still cross a limit or outreach a
        // leg. Give back part of the correction rather than refuse a speed that the plain walk
        // manages.
        let full = walk.drift.clone();
        let mut scale = 1.;
        let clip = loop {
            match walk.clip(times(), froude) {
                Err(e)
                    if scale > 0. && matches!(e.code.as_str(), "joint_limit" | "unreachable") =>
                {
                    scale = (scale - 0.25_f64).max(0.);
                    walk.drift = full
                        .iter()
                        .map(|t| t.map(|r| r.map(|v| v * scale)))
                        .collect();
                    walk.settle();
                }
                result => break result?,
            }
        };
        // Walkers look around and blink too. The eyes turn relative to where the keys aim them,
        // so the place they look at travels along.
        let clip = Clip {
            look: Some(crate::Look::new(1)),
            note: Some(crate::look::NOTE.into()),
            ..clip
        };
        Ok((
            clip.generated("walk", Some((body, fps)))?,
            Gait {
                speed_m_s: speed,
                step_length_m: step,
                cadence_steps_min: 120. / stride,
                stride_s: stride,
                froude,
                pelvis_rise_m: rise,
                pelvis_drop_m: -(walk.level + 0.5 * rise),
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, Frame, parse};

    #[test]
    fn feet_plant_roll_and_clear_the_ground() {
        for desc in [
            EXAMPLE_ADULT,
            EXAMPLE_CHILD,
            "26y woman 165cm 60kg",
            "36y man 160cm 100kg",
        ] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let (clip, gait) = Clip::walk(&b, None, 2., 60).unwrap();
            let (samples, r) = clip.sample(&b, 60).unwrap();
            assert_eq!(samples.len(), 121);
            // A sliding step would show the walking speed itself. The remainder is skin that
            // creases where the toes bend.
            let slip = r.peak_contact_slip_m_s / gait.speed_m_s;
            assert!(slip < 0.08, "{desc} {slip}");
            // The pelvis surges a little within each stride, so whole strides cover exactly
            // their length.
            let (whole, _) = Clip::walk(&b, None, 2. * gait.stride_s, 60).unwrap();
            let [first, last] = [&whole.keys[0], whole.keys.last().unwrap()]
                .map(|k| b.pose(&k.pose).unwrap().heads()[0][1]);
            assert!((last - first + 2. * gait.stride_s * gait.speed_m_s).abs() < 1e-9);
            let mut low = f64::INFINITY;
            let mut airborne = 0;
            for s in samples.iter().step_by(3) {
                let skin = b.skin_frame(&s.frame).unwrap();
                let floor = |side: f64| {
                    skin.iter()
                        .filter(|v| (v[0] - s.frame.heads()[0][0]) * side > 0. && v[2] < 0.3)
                        .map(|v| v[2])
                        .fold(f64::INFINITY, f64::min)
                };
                let (left, right) = (floor(1.), floor(-1.));
                low = low.min(left).min(right);
                // Walking always keeps one foot down.
                airborne += usize::from(left.min(right) > 0.012);
            }
            assert_eq!(airborne, 0, "{desc}");
            assert!(low > -0.012, "{desc} sinks {low}");
        }
    }

    #[test]
    fn swinging_hands_pass_beside_the_thighs() {
        for desc in [
            EXAMPLE_ADULT,
            EXAMPLE_CHILD,
            "26y woman 165cm 60kg",
            "40y woman 160cm 92kg",
            "8y boy 128cm 26kg",
            "24y woman 150cm 50kg",
            "70y woman 158cm 62kg",
        ] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let (clip, gait) = Clip::walk(&b, None, 2., 60).unwrap();
            let mut least = f64::INFINITY;
            // The arms swing half a stride apart, so half a stride shows both all the way.
            for i in 0..12 {
                let pose = clip
                    .pose_at(&b, gait.stride_s * f64::from(i) / 24.)
                    .unwrap();
                let frame = b.pose(&pose).unwrap();
                let skin = b.skin_frame(&frame).unwrap();
                for side in [Side::Left, Side::Right] {
                    let s = side.sign();
                    let wrist = side.arm() + 4;
                    // Include palm, metacarpals and all five digits through the
                    // little fingertip. The exact triangle distances in exported
                    // walks are checked separately by scripts/check_walk.py.
                    let hand = wrist..=wrist + 19;
                    let legs = ..41;
                    let hip = frame.heads()[0][0];
                    // The outermost point of the thigh in each cell of 4 mm, seen from the side.
                    let cell = |v: &Point| [v[1], v[2]].map(|x| (x / 0.004).floor() as i64);
                    let mut wall = std::collections::BTreeMap::new();
                    let mut points = vec![];
                    let mut thumb = 0;
                    for (v, row) in skin.iter().zip(b.skin()) {
                        let joint = usize::from(row.joints[0]);
                        if hand.contains(&joint) {
                            points.push(v);
                            thumb += usize::from(joint == wrist + 3);
                        } else if legs.contains(&joint) && s * (v[0] - hip) > 0. {
                            let far = wall.entry(cell(v)).or_insert(f64::NEG_INFINITY);
                            *far = far.max(s * v[0]);
                        }
                    }
                    assert!(thumb > 100);
                    for v in points {
                        if let Some(far) = wall.get(&cell(v)) {
                            least = least.min(s * v[0] - far);
                        }
                    }
                }
            }
            assert!(least.is_finite() && least > 0.005, "{desc} {least}");
        }
    }

    #[test]
    fn strides_repeat_and_alternate() {
        let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let (_, gait) = Clip::walk(&b, Some(1.2), 1., 30).unwrap();
        let (clip, _) = Clip::walk(&b, Some(1.2), 2.5 * gait.stride_s, 40).unwrap();
        let half = clip.at(0.5 * gait.stride_s).unwrap();
        let start = clip.at(0.).unwrap();
        for key in ["hip", "knee", "ankle", "shoulder"] {
            let gap = half.angle(&format!("left.{key}")) - start.angle(&format!("right.{key}"));
            assert!(gap.abs() < 2.5, "{key} {gap}");
        }
        let knees: Vec<f64> = clip
            .keys
            .iter()
            .map(|k| k.pose.angle("left.knee"))
            .collect();
        let peak = knees.iter().fold(0_f64, |m, &v| m.max(v));
        assert!((40.0..75.).contains(&peak), "{peak}");
        // The arm on one side moves against the leg on the same side.
        let together: f64 = clip
            .keys
            .iter()
            .map(|k| (k.pose.angle("left.hip") - 8.) * (k.pose.angle("left.shoulder") - 3.))
            .sum();
        assert!(together < 0.);
    }

    #[test]
    fn the_pelvis_leads_the_step_and_the_chest_answers() {
        for desc in [EXAMPLE_ADULT, "26y woman 165cm 60kg", EXAMPLE_CHILD] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let (_, gait) = Clip::walk(&b, None, 1., 30).unwrap();
            let (clip, _) = Clip::walk(&b, None, 2. * gait.stride_s, 60).unwrap();
            let at = |phase: f64| b.pose(&clip.at(phase * gait.stride_s).unwrap()).unwrap();
            let lead = |f: &Frame, i: usize, j: usize, k: usize| f.heads()[i][k] - f.heads()[j][k];
            let [left, right] = [Side::Left, Side::Right].map(Side::arm);
            // Forward is -Y. The left heel lands at phase one, the right at one and a half.
            for (phase, sign) in [(1., 1.), (1.5, -1.)] {
                let f = at(phase);
                assert!(sign * lead(&f, 2, 22, 1) < -0.005, "{desc} hips");
                assert!(sign * lead(&f, left, right, 1) > 0.005, "{desc} shoulders");
                // The other side of the pelvis drops once its foot has left the ground.
                let g = at(phase + 0.16);
                assert!(sign * lead(&g, 2, 22, 2) > 0.004, "{desc} drop");
            }
            // The leg turns against the pelvis, so each planted foot points ahead.
            for (ankle, start) in [(6, 1.), (26, 1.5)] {
                for step in 0..=12 {
                    let f = at(start + 0.05 + 0.025 * f64::from(step));
                    let now = sub(f.heads()[ankle + 6], f.heads()[ankle]);
                    let rest = b.bind_frame();
                    let was = sub(rest.heads()[ankle + 6], rest.heads()[ankle]);
                    let turn = now[0].atan2(-now[1]) - was[0].atan2(-was[1]);
                    assert!(
                        turn.to_degrees().abs() < 1.5,
                        "{desc} {ankle} {step} {turn}"
                    );
                }
            }
        }
    }

    #[test]
    fn balance_costs_no_speed() {
        // The fastest walks at 0.1 m/s steps before the pelvis was placed for balance.
        for (desc, top) in [
            (EXAMPLE_ADULT, 1.6),
            (EXAMPLE_CHILD, 1.4),
            ("26y woman 165cm 60kg", 1.6),
        ] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            assert!(Clip::walk(&b, Some(top), 2.5, 24).is_ok(), "{desc}");
        }
    }

    #[test]
    fn speed_and_length_have_limits() {
        let b = Body::fit(&parse(EXAMPLE_CHILD).unwrap()).unwrap();
        assert!(Clip::walk(&b, Some(f64::NAN), 1., 30).is_err());
        assert!(Clip::walk(&b, Some(9.), 1., 30).is_err());
        let e = Clip::walk(&b, Some(2.9), 1., 30).unwrap_err();
        assert!(
            matches!(e.code.as_str(), "joint_limit" | "unreachable"),
            "{e:?}"
        );
        let long = Clip::walk(&b, None, 20., 60).unwrap_err();
        assert_eq!(long.code, "too_many_frames");
    }
}
