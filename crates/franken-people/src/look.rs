//! Eyes are never still either. They jump from one place to the next, the head follows a large jump
//! late, the lids go along and blink.
//!
//! Peak speed of a jump follows its size as in 7 adults with normal sight (Guadron and others
//! 2023). Blinks come as often as in 150 people at rest (Bentivoglio and others 1997) and take the
//! times of `motion::face`. Where the eyes go, and how the head takes part, is our choice.
use crate::{
    Body, Error, Frame, Point, Pose, Result, bounded,
    math::*,
    motion::blink,
    rig::inverse,
    shape::smooth,
    stand::{Draw, ease},
};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

/// Speed gained per degree of a small jump, and the speed that large ones approach.
const PER_DEG: f64 = 107.;
const FASTEST_DEG_S: f64 = 616.;
/// Blinks per minute at rest, and the least time between the starts of two of them.
const BLINKS_PER_MIN: f64 = 17.;
const APART_S: f64 = 0.8;
/// Distance of the place at which a person looks when the clip names none.
const AHEAD_M: f64 = 2.;
/// The head takes over what a place is further to the side or up than this.
const EYES_ALONE_DEG: f64 = 15.;
/// The head starts this much later than the eyes and takes this long.
const LATE_S: f64 = 0.05;
const HEAD_S: f64 = 0.5;
/// The upper and lower margins follow the eye through the allowed 25 degrees down.
const FOLLOW_DEG: f64 = 25.;
const RAISE_PER_DEG: f64 = 0.11;

pub(crate) const NOTE: &str = "Jumps of the eyes have the speed that Guadron and others 2023 measured, and blinks the rate at rest of Bentivoglio and others 1997. Where the eyes go is our choice.";

/// Eyes that look around and blink on top of the keys of a clip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    /// Any whole number. The same one gives the same motion.
    pub seed: u64,
    /// The place in metres that holds the attention. When absent, the eyes keep to where the keys
    /// turn them, two metres away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_m: Option<Point>,
    /// Size of the wandering around that place. Zero stares.
    #[serde(default = "one")]
    pub wander: f64,
    #[serde(default = "often")]
    pub blinks_per_min: f64,
}

fn one() -> f64 {
    1.
}
fn often() -> f64 {
    BLINKS_PER_MIN
}

/// Speed and duration of a jump of so many degrees.
pub(crate) fn jump(deg: f64) -> [f64; 2] {
    let speed = deg / (1. / PER_DEG + deg / FASTEST_DEG_S);
    [speed, PI / 2. * deg / speed.max(1e-9)]
}

/// The way of a jump from 0 to 1. Its speed is half a wave.
fn fling(x: f64) -> f64 {
    0.5 - 0.5 * (PI * x.clamp(0., 1.)).cos()
}

/// Eyes at rest on one place, from this time on. Turns to the left and up, in degrees.
#[derive(Debug, Clone, Copy)]
struct Rest {
    from_s: f64,
    turn: [f64; 2],
}

/// What the eyes do at one time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Glance {
    /// Turn of the gaze away from the place of attention, to the left and up, in degrees.
    pub gaze: [f64; 2],
    /// The part that the head turns.
    pub head: [f64; 2],
    /// 1 when a blink has shut the lids.
    pub shut: f64,
}

/// Part of a turn that the head takes over. It leaves small ones to the eyes.
fn head_part(turn: [f64; 2]) -> [f64; 2] {
    let size = turn[0].hypot(turn[1]);
    turn.map(|v| 0.5 * v * smooth(size, 6., 14.))
}

impl Look {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            at_m: None,
            wander: 1.,
            blinks_per_min: BLINKS_PER_MIN,
        }
    }

    pub(crate) fn validate(&self) -> Result<()> {
        bounded("wander", self.wander, 0., 2.)?;
        bounded("blinks_per_min", self.blinks_per_min, 0., 40.)?;
        for v in self.at_m.unwrap_or_default() {
            bounded("at_m", v, -1000., 1000.)?;
        }
        Ok(())
    }

    /// Where the eyes rest during one round of the clip, in order.
    fn rests(&self, length_s: f64) -> Vec<Rest> {
        let mut draw = Draw(self.seed ^ 0x6c6f_6f6b);
        let mut out = Vec::new();
        let mut from_s = 0.;
        let mut far = false;
        while from_s < length_s {
            // Now and then a glance goes away from what holds the attention, and comes back.
            far = !far && draw.next() < 0.2;
            let turn = if far {
                let way = if draw.next() < 0.5 { -1. } else { 1. };
                [way * draw.between([9., 16.]), draw.between([-7., 3.])]
            } else {
                [draw.between([-2.2, 2.2]), draw.between([-1.8, 1.2])]
            };
            out.push(Rest {
                from_s,
                turn: turn.map(|v| self.wander * v),
            });
            from_s += if far {
                draw.between([0.6, 1.4])
            } else {
                draw.between([0.5, 2.6])
            };
        }
        // Fit a whole round into the clip. It starts in the middle of a rest.
        let first = 0.5 * out.get(1).map_or(from_s, |r| r.from_s);
        for rest in &mut out {
            rest.from_s = (rest.from_s * length_s / from_s + first * length_s / from_s) % length_s;
        }
        out.sort_by(|a, b| a.from_s.total_cmp(&b.from_s));
        out
    }

    /// Starts of the blinks in one round.
    fn blinks(&self, length_s: f64, rests: &[Rest]) -> Vec<f64> {
        let count = (length_s * self.blinks_per_min / 60.).round() as usize;
        if count == 0 {
            return vec![];
        }
        let mut draw = Draw(self.seed ^ 0x0062_6c69_6e6b);
        let spare = (length_s / count as f64 - APART_S).max(0.);
        // Waiting times have a long tail. An exponential one is the simplest.
        let waits: Vec<f64> = (0..count)
            .map(|_| -(1. - 0.95 * draw.next()).ln())
            .collect();
        let all: f64 = waits.iter().sum();
        let mut at = draw.next() * length_s;
        let mut out = Vec::new();
        for wait in waits {
            out.push(at.rem_euclid(length_s));
            at += APART_S.min(length_s / count as f64) + wait / all * spare * count as f64;
        }
        // People blink as they turn their eyes far, so a blink waits for such a turn close by.
        let far = |i: usize| {
            let [a, b] = [&rests[(i + rests.len() - 1) % rests.len()], &rests[i]];
            (b.turn[0] - a.turn[0]).hypot(b.turn[1] - a.turn[1]) > 8.
        };
        for i in 0..count {
            let clear = |s: f64| {
                (0..count).filter(|&j| j != i).all(|j| {
                    let apart = (s - out[j]).abs();
                    apart.min(length_s - apart) >= APART_S
                })
            };
            let near = (0..rests.len())
                .filter(|&k| far(k))
                .map(|k| rests[k].from_s)
                .find(|&s| (s - out[i]).abs() < 0.35 && clear(s));
            if let Some(time) = near {
                out[i] = time;
            }
        }
        out
    }

    /// The eyes at one time of a clip that repeats after `length_s`.
    pub(crate) fn at(&self, t: f64, length_s: f64) -> Glance {
        let rests = self.rests(length_s);
        let last = rests[rests.len() - 1].turn;
        let (mut gaze, mut head) = (last, head_part(last));
        let mut before = last;
        for rest in &rests {
            let delta = [0, 1].map(|k| rest.turn[k] - before[k]);
            let far = [head_part(rest.turn), head_part(before)];
            let [_, takes] = jump(delta[0].hypot(delta[1]).max(0.01));
            // What is left from the round before joins what this one has done so far.
            let done = |after: f64, takes: f64, way: fn(f64) -> f64| {
                way(after / takes) + way((after + length_s) / takes) - 1.
            };
            let eyes = done(t - rest.from_s, takes, fling);
            let turned = done(t - rest.from_s - LATE_S, HEAD_S, ease);
            for k in 0..2 {
                gaze[k] += delta[k] * eyes;
                head[k] += (far[0][k] - far[1][k]) * turned;
            }
            before = rest.turn;
        }
        // Even an eye at rest drifts by a tenth of a degree or two.
        let mut draw = Draw(self.seed ^ 0x0064_7269_6674);
        for part in &mut gaze {
            for turns in [0.45, 0.8, 1.3] {
                let rounds = (turns * length_s).round().max(1.);
                let phase = draw.next() + rounds * t / length_s;
                *part += 0.06 * self.wander * (TAU * phase).sin();
            }
        }
        let shut = self
            .blinks(length_s, &rests)
            .into_iter()
            .map(|s| blink((t - s).rem_euclid(length_s)))
            .fold(0., f64::max);
        Glance { gaze, head, shut }
    }
}

// Sideways turn, rise and convergence that point both eyes at one place.
fn aim(frame: &Frame, eyes: [usize; 2], head: usize, goal: Point) -> [(&'static str, f64); 3] {
    let [l, r] = eyes.map(|j| {
        let way = sub(goal, frame.heads()[j]);
        let d = unit(rot(inverse(frame.world[head]), way));
        [d[0].asin(), d[2].atan2(-d[1])].map(f64::to_degrees)
    });
    [
        ("eyes", 0.5 * (l[0] + r[0])),
        ("eyes_up", 0.5 * (l[1] + r[1])),
        ("converge", 0.5 * (r[0] - l[0])),
    ]
}

fn follow_lids(pose: &mut Pose, blink: f64) {
    let rise = pose.angle("eyes_up");
    for side in ["left", "right"] {
        let of = |name: &str| pose.expression.get(name).copied().unwrap_or(0.);
        let [close, raise] = ["lid_close", "lid_raise"].map(|k| format!("{side}.{k}"));
        let follow = format!("{side}.lid_follow");
        let down = of(&follow).max((-rise / FOLLOW_DEG).clamp(0., 1.));
        // An authored wink survives gaze unchanged. A real blink uses
        // the remaining opening independently on each side.
        let shut = of(&close) + (1. - of(&close)) * blink;
        let up = (of(&raise) + (RAISE_PER_DEG * rise).max(0.)).min(1.) * (1. - blink);
        for (name, value) in [(close, shut), (raise, up), (follow, down)] {
            if value > 0. || pose.expression.contains_key(&name) {
                pose.expression.insert(name, value);
            }
        }
    }
}

impl Body {
    /// Aim both eyes at one point in body space (metres) in a still pose.
    /// The caller places the head. Only the eyes and their accompanying lid
    /// movement change. No random glance, head turn or blink is added.
    /// Use an input without explicit eye angles, including on subsequent calls.
    pub fn look_at(&self, pose: &Pose, at_m: Point) -> Result<Pose> {
        for v in at_m {
            bounded("at_m", v, -1000., 1000.)?;
        }
        if ["eyes", "eyes_up", "converge"]
            .into_iter()
            .any(|key| pose.angles_deg.contains_key(key))
        {
            return Err(Error::new(
                "invalid_pose",
                "A gaze target conflicts with explicit eye angles",
                "Remove eyes, eyes_up and converge from the input pose, or omit the target.",
            ));
        }
        let frame = self.pose(pose)?;
        let eyes = [self.index("left.eye")?, self.index("right.eye")?];
        let head = self.index("head")?;
        let [left, right] = eyes.map(|j| frame.heads()[j]);
        let ahead = sub(at_m, mul(add(left, right), 0.5));
        if length(ahead) < 0.1 || rot(inverse(frame.world[head]), ahead)[1] >= 0. {
            return Err(Error::new(
                "invalid_target",
                "The gaze target is too close or outside the forward half of the head",
                "Choose a point in front of the eyes at least 0.1 m from their midpoint.",
            ));
        }
        let mut result = pose.clone();
        for (key, angle) in aim(&frame, eyes, head, at_m) {
            result.set(key, angle)?;
        }
        follow_lids(&mut result, 0.);
        result.validate()?;
        Ok(result)
    }

    /// The pose with its head and eyes turned to what the clip looks at, and its lids to match.
    /// `still` is the pose before it began to sway. The eyes hold the place that it looks at.
    pub(crate) fn look(
        &self,
        pose: &Pose,
        still: &Pose,
        how: &Look,
        t: f64,
        length_s: f64,
    ) -> Result<Pose> {
        self.glance(pose, still, how, how.at(t, length_s))
            .map_err(|mut e| {
                e.message = format!("Looking at {t:.2} s. {}", e.message);
                e
            })
    }

    fn glance(&self, pose: &Pose, still: &Pose, how: &Look, now: Glance) -> Result<Pose> {
        let eyes = [self.index("left.eye")?, self.index("right.eye")?];
        let head = self.index("head")?;
        let between = |frame: &Frame| {
            let place = eyes.map(|j| frame.heads()[j]);
            mul(add(place[0], place[1]), 0.5)
        };
        let mut calm = self.articulate(still)?;
        let target = how.at_m.unwrap_or_else(|| {
            let ways = eyes.map(|j| rot(calm.world[j], [0., -1., 0.]));
            add(between(&calm), mul(unit(add(ways[0], ways[1])), AHEAD_M))
        });
        let ahead = sub(target, between(&calm));
        if dot(ahead, ahead).sqrt() < 0.1 {
            return Err(Error::new(
                "invalid_clip",
                "The place to look at is inside the head",
                "Keep it at least 0.1 m in front of the eyes.",
            ));
        }
        let mut pose = pose.clone();
        // The place itself has to be within reach. Wandering around it stops at the limits.
        if how.at_m.is_some() {
            let mut turned = still.clone();
            let [(_, left), (_, up), _] = aim(&calm, eyes, head, target);
            for (key, angle, sign) in [("gaze", left, 1.), ("neck", up, -1.)] {
                let by = sign * (angle - angle.clamp(-EYES_ALONE_DEG, EYES_ALONE_DEG));
                pose.set(key, pose.angle(key) + by)?;
                turned.set(key, turned.angle(key) + by)?;
            }
            calm = self.articulate(&turned)?;
        }
        for (key, angle) in aim(&calm, eyes, head, target) {
            pose.set(key, angle)?;
        }
        for (key, by) in [("gaze", now.head[0]), ("neck", -now.head[1])] {
            let angle = pose.angle(key) + by;
            pose.set_within(key, angle)?;
        }
        let frame = self.articulate(&pose)?;
        // Turns count from the head, so they also hold for a person who lies down. They go around
        // the middle between the eyes, so both meet at the same place.
        let base = calm.world[head];
        let middle = between(&frame);
        let ahead = rot(inverse(base), sub(target, middle));
        let far = dot(ahead, ahead).sqrt();
        let left = ahead[0].atan2(-ahead[1]) + now.gaze[0].to_radians();
        let up = (ahead[2] / far).asin() + now.gaze[1].to_radians();
        let way = [up.cos() * left.sin(), -up.cos() * left.cos(), up.sin()];
        let turns = aim(&frame, eyes, head, add(middle, mul(rot(base, way), far)));
        for (key, angle) in turns {
            pose.set_within(key, angle)?;
        }
        follow_lids(&mut pose, now.shut);
        pose.validate()?;
        Ok(pose)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Clip, EXAMPLE_ADULT, parse};
    use std::f64::consts::FRAC_1_SQRT_2;

    const STEP: f64 = 0.001;

    fn size(a: [f64; 2], b: [f64; 2]) -> f64 {
        (a[0] - b[0]).hypot(a[1] - b[1])
    }

    #[test]
    fn jumps_have_the_measured_speed() {
        for seed in 0..6 {
            let look = Look::new(seed);
            let rests = look.rests(30.);
            assert!(rests.windows(2).all(|w| w[1].from_s - w[0].from_s > 0.4));
            let mut seen = 0;
            for w in rests.windows(2) {
                let deg = size(w[1].turn, w[0].turn);
                if deg < 1.5 {
                    continue;
                }
                let speed = |i: i32| {
                    let t = w[1].from_s + f64::from(i) * STEP;
                    size(look.at(t + STEP, 30.).gaze, look.at(t, 30.).gaze) / STEP
                };
                let peak = (-5..90).map(speed).fold(0., f64::max);
                let known = deg / (1. / 107. + deg / 616.);
                assert!((peak / known - 1.).abs() < 0.1, "{deg}: {peak} of {known}");
                seen += 1;
            }
            assert!(seen > 5, "{seen} jumps");
        }
        let mut stare = Look::new(1);
        stare.wander = 0.;
        assert_eq!(stare.at(3., 30.).gaze, stare.at(9., 30.).gaze);
    }

    #[test]
    fn blinks_come_as_often_as_measured_and_shut_the_eye() {
        for seed in 0..6 {
            let look = Look::new(seed);
            let shut: Vec<_> = (0..60_000)
                .map(|i| look.at(f64::from(i) * STEP, 60.).shut)
                .collect();
            let closes = shut.windows(2).filter(|w| w[0] < 1. && w[1] >= 1.).count();
            assert!((15..=17).contains(&closes), "{closes} blinks a minute");
            let open = shut.iter().filter(|s| **s < 0.05).count();
            assert!(open > 45_000, "open for {open} ms of 60 s");
        }
        for seed in 0..200 {
            let mut look = Look::new(seed);
            for (length, often) in [(7.4, 17.), (30., 17.), (30., 40.)] {
                look.blinks_per_min = often;
                let mut starts = look.blinks(length, &look.rests(length));
                starts.sort_by(f64::total_cmp);
                starts.push(starts[0] + length);
                let least = starts
                    .windows(2)
                    .map(|w| w[1] - w[0])
                    .fold(length, f64::min);
                assert!(least > APART_S - 1e-9, "{seed} {length}: {least} s apart");
            }
        }
    }

    #[test]
    fn a_round_ends_where_it_began() {
        for seed in 0..20 {
            for length in [2.5, 10., 30.] {
                let look = Look::new(seed);
                let list = |g: Glance| [g.gaze[0], g.gaze[1], g.head[0], g.head[1], 10. * g.shut];
                let [end, start] = [length - 1e-7, 0.].map(|t| list(look.at(t, length)));
                for k in 0..5 {
                    assert!((end[k] - start[k]).abs() < 1e-3, "{seed} {length} {k}");
                }
                assert_eq!(look.at(1., length), Look::new(seed).at(1., length));
            }
        }
    }

    #[test]
    fn looking_down_carries_both_rims_without_counting_as_a_blink() {
        let mut input = Pose::default();
        input.edit("eyes_up=-20").unwrap();
        input.express("left.lid_close=0.25").unwrap();
        input.express("right.lid_follow=0.9").unwrap();
        follow_lids(&mut input, 0.);
        assert_eq!(input.expression["left.lid_follow"], 0.8);
        assert_eq!(input.expression["right.lid_follow"], 0.9);
        assert_eq!(input.expression["left.lid_close"], 0.25);
        assert!(!input.expression.contains_key("right.lid_close"));
        follow_lids(&mut input, 0.5);
        assert_eq!(input.expression["left.lid_close"], 0.625);
        assert_eq!(input.expression["right.lid_close"], 0.5);
    }

    #[test]
    fn both_eyes_fixate_without_turning_the_head() {
        let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let eyes = ["left.eye", "right.eye"].map(|key| b.index(key).unwrap());
        let head = b.index("head").unwrap();
        for preset in ["stand", "violin"] {
            let mut input = Pose::preset(preset).unwrap();
            input.express("left.lid_close=0.35").unwrap();
            input.express("right.corner_pull=0.42").unwrap();
            input.express("right.lid_tighten=0.12").unwrap();
            let rest = b.pose(&input).unwrap();
            let [l, r] = eyes.map(|j| rest.heads()[j]);
            let middle = mul(add(l, r), 0.5);
            let mut convergence = Vec::new();
            for offset in [
                [0., -0.24, 0.],
                [0., -4., 0.],
                [0.24, -0.6, 0.08],
                [-0.24, -0.6, -0.08],
            ] {
                let goal = add(middle, rot(rest.world[head], offset));
                let aimed = b.look_at(&input, goal).unwrap();
                let frame = b.pose(&aimed).unwrap();
                assert_eq!(rest.heads()[head], frame.heads()[head]);
                assert_eq!(rest.world[head], frame.world[head]);
                assert_eq!(aimed.expression["right.corner_pull"], 0.42);
                assert_eq!(
                    aimed.expression["right.lid_tighten"],
                    input.expression["right.lid_tighten"]
                );
                for j in eyes {
                    let way = rot(frame.world[j], [0., -1., 0.]);
                    let error = dist(way, unit(sub(goal, frame.heads()[j])));
                    assert!(error < 1e-6, "{preset} {offset:?} {j} {error}");
                }
                assert!(aimed.angle("converge") > 0.);
                convergence.push(aimed.angle("converge"));
                if offset[0] == 0. {
                    assert!(aimed.angle("eyes").abs() < 1e-6);
                } else if offset[2] > 0. {
                    assert!(aimed.expression["right.lid_raise"] > 0.);
                } else {
                    assert_eq!(aimed.expression["left.lid_close"], 0.35);
                    assert!(aimed.expression["left.lid_follow"] > 0.);
                }
            }
            assert!(convergence[0] > convergence[1]);
        }
    }

    #[test]
    fn a_still_look_refuses_conflicts_and_unreachable_targets() {
        let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let p = Pose::preset("stand").unwrap();
        let f = b.pose(&p).unwrap();
        let eye = f.heads()[b.index("left.eye").unwrap()];
        for (delta, code) in [
            ([0.; 3], "invalid_target"),
            ([0., 0.5, 0.], "invalid_target"),
            ([0.7, -0.3, 0.], "joint_limit"),
            ([0., -0.3, 0.7], "joint_limit"),
            ([f64::NAN, -1., 0.], "out_of_range"),
            ([0., -1001., 0.], "out_of_range"),
        ] {
            let err = b.look_at(&p, add(eye, delta)).unwrap_err();
            assert_eq!(err.code, code, "{delta:?}");
        }
        for key in ["eyes", "eyes_up", "converge"] {
            let mut conflict = p.clone();
            conflict.set(key, 0.).unwrap();
            let err = b.look_at(&conflict, add(eye, [0., -1., 0.])).unwrap_err();
            assert_eq!(err.code, "invalid_pose");
        }
    }

    /// Whatever body and head do, both eyes point at one place.
    #[test]
    fn both_eyes_meet_on_the_target() {
        let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        for at_m in [
            None,
            Some([0.25, -0.6, 1.5]),
            Some([-0.5, -3., 1.9]),
            // Only with the help of the head.
            Some([1.2, -0.5, 1.1]),
        ] {
            let mut clip = Clip::preset("wait", 30.).unwrap();
            let mut look = Look::new(3);
            (look.at_m, look.wander) = (at_m, 0.);
            clip.look = Some(look);
            // The keys stand still and look straight ahead.
            let calm = b.pose(&clip.keys[0].pose).unwrap();
            let [l, r] = ["left.eye", "right.eye"].map(|n| calm.heads()[b.index(n).unwrap()]);
            let ahead = add(mul(add(l, r), 0.5), [0., -2., 0.]);
            for i in 0..12 {
                let pose = clip.pose_at(&b, 2.5 * f64::from(i)).unwrap();
                let frame = b.pose(&pose).unwrap();
                let eyes = ["left.eye", "right.eye"].map(|n| b.index(n).unwrap());
                let place = eyes.map(|j| frame.heads()[j]);
                let target = at_m.unwrap_or(ahead);
                for k in 0..2 {
                    let points = rot(frame.world[eyes[k]], [0., -1., 0.]);
                    let off = dot(points, unit(sub(target, place[k]))).min(1.).acos();
                    assert!(off.to_degrees() < 0.2, "{at_m:?} {i}: {}", off.to_degrees());
                }
            }
        }
        let mut clip = Clip::preset("wait", 30.).unwrap();
        let mut behind = Look::new(3);
        behind.at_m = Some([0., 2., 1.6]);
        clip.look = Some(behind);
        let e = clip.pose_at(&b, 1.).unwrap_err();
        assert_eq!(e.code, "joint_limit");
        assert!(e.message.starts_with("Looking at 1.00 s."), "{}", e.message);
    }

    /// Without a place of its own, a look keeps what the keys do with head, eyes and lids.
    #[test]
    fn a_look_follows_the_keys_in_any_posture() {
        let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let mut turned = Pose::preset("stand").unwrap();
        turned.set("gaze", 60.).unwrap();
        turned.set("neck", 30.).unwrap();
        // A glance to the left goes past the limit from here and has to stop there.
        turned.set("eyes", 20.).unwrap();
        let mut lying = Pose::preset("stand").unwrap();
        lying.support = crate::Support::Free;
        lying.rotation_xyzw = Some([-FRAC_1_SQRT_2, 0., 0., FRAC_1_SQRT_2]);
        for pose in [turned, lying] {
            let still = Glance {
                gaze: [0.; 2],
                head: [0.; 2],
                shut: 0.,
            };
            let seen = b.glance(&pose, &pose, &Look::new(1), still).unwrap();
            for key in ["gaze", "neck", "eyes", "eyes_up"] {
                let off = seen.angle(key) - pose.angle(key);
                assert!(off.abs() < 0.1, "{key} is off by {off} deg");
            }
            let near = seen.angle("converge");
            assert!((0.7..1.2).contains(&near), "{near}");
            for seed in 0..5 {
                let look = Look::new(seed);
                for i in 0..200 {
                    b.look(&pose, &pose, &look, 0.05 * f64::from(i), 10.)
                        .unwrap();
                }
            }
        }
        // A blink also shuts an eye that was wide open.
        let mut wide = Pose::preset("stand").unwrap();
        wide.express("lid_raise=0.5").unwrap();
        let blink = Glance {
            gaze: [0.; 2],
            head: [0.; 2],
            shut: 1.,
        };
        let shut = b.glance(&wide, &wide, &Look::new(1), blink).unwrap();
        for side in ["left", "right"] {
            assert_eq!(shut.expression[&format!("{side}.lid_close")], 1.);
            assert_eq!(shut.expression[&format!("{side}.lid_raise")], 0.);
        }
    }
}
