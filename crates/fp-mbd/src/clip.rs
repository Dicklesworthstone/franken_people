//! A fall as an ordinary clip for `people animate`.
//!
//! The solver knows turns of links. The rig knows named controls with limits, and at 90 degrees
//! of hip flexion two of them turn the thigh about the same line. So the controls of a ball
//! joint are fitted: the closest turn inside the limits, and among equals the one next to the
//! frame before. The rig also moves the collarbone with the arm, which the solver does not, so
//! each limb is then shifted until its far joints are where the solver has them. What the rig
//! still cannot follow is measured and returned as [`Gap`].
use crate::{Coordinate, Fall, Lumping, Person, compose, refused, turn, vec3};
use franken_people::{Clip, Easing, Key, Point, Pose, Result, Support};
use fs_ga::{Se3, So3, So3Tangent, Vec3};
use fs_mbd::articulated::{BaseState, JointKind, forward_kinematics};
use serde::Serialize;

/// Pull towards the angles of the frame before, over the pull towards the turn itself.
const STEADY: f64 = 1e-5;

/// Metres of error at the far joints that are worth one radian away from the turns of the solver.
const LOYAL: f64 = 0.02;
const ROUNDS: usize = 6;
/// The controls that place a limb, and the two links whose joints they place.
const LIMBS: [([&str; 4], [&str; 2]); 2] = [
    (
        ["shoulder", "abduct", "arm_twist", "elbow"],
        ["forearm", "hand"],
    ),
    (["hip", "hip_out", "turnout", "knee"], ["shank", "foot"]),
];

/// The largest difference between the clip and the solver over all keys.
#[derive(Debug, Clone, Serialize)]
pub struct Gap {
    /// Between both centres of mass of one link.
    pub worst_offset: Lumping,
    pub worst_turn: Lumping,
    /// Depth of the lowest skin of the rig under the ground, and when.
    pub deepest_skin_mm: f64,
    pub deepest_skin_s: f64,
    pub deepest_skin_link: String,
}

/// One control of a ball joint in the order in which the rig applies them.
#[derive(Clone, Copy)]
struct Turn {
    axis: Vec3,
    lo: f64,
    hi: f64,
}

/// The rig applies the controls of a joint in this order. The first one turns about an axis of
/// the parent, the last one about an axis of the child.
fn order(link: &str) -> &'static [&'static str] {
    match link.rsplit_once('.').map_or(link, |(_, n)| n) {
        "torso" => &["twist", "lean", "spine"],
        "head" => &["gaze", "neck"],
        "upper_arm" => &["shoulder", "abduct", "arm_twist"],
        "hand" => &["pronate", "wrist", "deviation"],
        "thigh" => &["turnout", "hip", "hip_out"],
        _ => &[],
    }
}

fn turns(of: &[&Coordinate]) -> Vec<Turn> {
    of.iter()
        .map(|c| Turn {
            axis: vec3(c.axis),
            lo: c.min_rad * c.gain,
            hi: c.max_rad * c.gain,
        })
        .collect()
}

fn about(axis: Vec3, angle: f64) -> Result<So3> {
    So3::exp(So3Tangent::new(axis.scale(angle))).map_err(refused)
}

/// Solve `a x = b` for a small symmetric positive matrix.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for i in 0..n {
        for r in i + 1..n {
            let f = a[r][i] / a[i][i];
            for c in i..n {
                a[r][c] -= f * a[i][c];
            }
            b[r] -= f * b[i];
        }
    }
    for i in (0..n).rev() {
        let known: f64 = (i + 1..n).map(|c| a[i][c] * b[c]).sum();
        b[i] = (b[i] - known) / a[i][i];
    }
    b
}

/// Angles inside the limits whose product is closest to `target`.
fn fit(turns: &[Turn], target: So3, before: &[f64]) -> Result<Vec<f64>> {
    let n = turns.len();
    let mut x = before.to_vec();
    for _ in 0..60 {
        let mut after = So3::identity();
        let mut slope = vec![Vec3::new(0., 0., 0.); n];
        for i in (0..n).rev() {
            slope[i] = after.inverse().rotate(turns[i].axis).map_err(refused)?;
            after = compose(about(turns[i].axis, x[i])?, after)?;
        }
        let miss = compose(after.inverse(), target)?.log().angular;
        // Controls at a limit that the solution would push further stay there.
        let mut free: Vec<usize> = (0..n).collect();
        let mut next = x.clone();
        while !free.is_empty() {
            let a = free
                .iter()
                .map(|&i| {
                    free.iter()
                        .map(|&j| slope[i].dot(slope[j]) + if i == j { STEADY } else { 0. })
                        .collect()
                })
                .collect();
            let b = free
                .iter()
                .map(|&i| slope[i].dot(miss) - STEADY * (x[i] - before[i]))
                .collect();
            let step = solve(a, b);
            next = x.clone();
            let mut stuck = None;
            for (&i, d) in free.iter().zip(step) {
                // A long step near a degenerate turn would leave the region where it is valid.
                let to = x[i] + d.clamp(-0.5, 0.5);
                next[i] = to.clamp(turns[i].lo, turns[i].hi);
                if next[i] == x[i] && to != next[i] {
                    stuck = Some(i);
                }
            }
            match stuck {
                Some(i) => free.retain(|&k| k != i),
                None => break,
            }
        }
        let moved = x
            .iter()
            .zip(&next)
            .map(|(a, b)| (a - b).abs())
            .fold(0., f64::max);
        x = next;
        if moved < 1e-9 {
            break;
        }
    }
    Ok(x)
}

/// Scale two angles back into the combined envelope that the rig enforces.
fn inside(pose: &mut Pose, first: &str, second: &str, ends: [f64; 2], signed: bool) -> Result<()> {
    let (a, b) = (pose.angle(first), pose.angle(second));
    let past = |x: f64| if signed { x } else { x.max(0.) };
    let use_ = (a.max(0.) / ends[0]).hypot(past(b) / ends[1]);
    if use_ > 1. {
        for (name, x) in [(first, a), (second, b)] {
            pose.set(name, x / (use_ * (1. + 1e-9)))?;
        }
    }
    Ok(())
}

/// The combined limits of the shoulders and hips.
fn envelope(pose: &mut Pose) -> Result<()> {
    for side in ["left", "right"] {
        let of = |name: &str| format!("{side}.{name}");
        inside(pose, &of("shoulder"), &of("abduct"), [170., 165.], false)?;
        inside(pose, &of("hip"), &of("hip_out"), [126., 54.], true)?;
    }
    Ok(())
}

impl Person<'_> {
    fn control(&self, side: &str, name: &str) -> &Coordinate {
        let full = format!("{side}.{name}");
        self.kept
            .iter()
            .find(|c| c.control == full)
            .expect("every limb control moves a link")
    }

    /// Shifts the controls of one limb until its two far joints are closest to the solver's.
    fn shift(
        &self,
        pose: &mut Pose,
        side: &str,
        controls: [&str; 4],
        ends: [&str; 2],
        placed: &[Se3],
    ) -> Result<()> {
        let of = controls.map(|name| self.control(side, name));
        let [near, far] = ends.map(|name| self.link(&format!("{side}.{name}")));
        let ends = [near?, far?];
        let miss = |pose: &Pose| -> Result<Vec<Vec3>> {
            let frame = self.body.pose(pose)?;
            ends.iter()
                .map(|&link| {
                    let want = placed[link].transform_point(Vec3::new(0., 0., 0.));
                    Ok(want.map_err(refused)? - vec3(frame.heads()[self.bones[link].carrier]))
                })
                .collect()
        };
        let angles = |pose: &Pose| of.map(|c| pose.angle(&c.control).to_radians() * c.gain);
        let first = angles(pose);
        let loyal = LOYAL * LOYAL;
        // The combined limit of the hip can turn a step into a worse one, so the best pose stays.
        let mut best = (f64::INFINITY, pose.clone());
        for round in 0..=ROUNDS {
            let (x, off) = (angles(pose), miss(pose)?);
            let apart: f64 = x.iter().zip(first).map(|(a, b)| (a - b).powi(2)).sum();
            let cost = off.iter().map(|o| o.dot(*o)).sum::<f64>() + loyal * apart;
            if cost < best.0 {
                best = (cost, pose.clone());
            }
            if round == ROUNDS {
                break;
            }
            let mut slopes = Vec::with_capacity(of.len());
            for (c, x) in of.iter().zip(x) {
                // One of the two directions stays inside the limits.
                let probe = |d: f64| {
                    let mut other = pose.clone();
                    set(&mut other, c, x + d)?;
                    Ok::<_, franken_people::Error>((d, miss(&other)?))
                };
                let up = x + 0.01 <= c.max_rad * c.gain;
                let (d, moved) = match probe(if up { 0.01 } else { -0.01 }) {
                    Ok(found) => found,
                    Err(_) => probe(if up { -0.01 } else { 0.01 })?,
                };
                slopes.push(
                    off.iter()
                        .zip(moved)
                        .map(|(a, b)| (*a - b).scale(1. / d))
                        .collect::<Vec<Vec3>>(),
                );
            }
            let dot = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).map(|(a, b)| a.dot(*b)).sum::<f64>();
            let a = (0..of.len())
                .map(|i| {
                    (0..of.len())
                        .map(|j| dot(&slopes[i], &slopes[j]) + if i == j { loyal } else { 0. })
                        .collect()
                })
                .collect();
            let b = (0..of.len())
                .map(|i| dot(&slopes[i], &off) - loyal * (x[i] - first[i]))
                .collect();
            for ((c, x), step) in of.iter().zip(x).zip(solve(a, b)) {
                set(pose, c, x + step.clamp(-0.3, 0.3))?;
            }
            envelope(pose)?;
        }
        *pose = best.1;
        Ok(())
    }

    /// Turns the hand as the solver has it, after the arm moved.
    fn aim_hand(&self, pose: &mut Pose, side: &str, placed: &[Se3]) -> Result<()> {
        let link = self.link(&format!("{side}.hand"))?;
        let of: Vec<&Coordinate> = order("hand")
            .iter()
            .map(|n| self.control(side, n))
            .collect();
        let before: Vec<f64> = of
            .iter()
            .map(|c| pose.angle(&c.control).to_radians() * c.gain)
            .collect();
        for c in &of {
            set(pose, c, 0.)?;
        }
        let bone = &self.bones[link];
        let arm = compose(
            turn(&self.body.pose(pose)?, bone.carrier)?,
            bone.zero.inverse(),
        )?;
        let target = compose(arm.inverse(), placed[link].rotation())?;
        for (c, x) in of.iter().zip(fit(&turns(&of), target, &before)?) {
            set(pose, c, x)?;
        }
        Ok(())
    }

    /// The fall as a clip with one key per instant, and how well the rig follows it.
    pub fn clip(&self, fall: &Fall) -> Result<(Clip, Gap)> {
        let links = self.model.links();
        let mut before: Vec<Vec<f64>> = links
            .iter()
            .map(|l| vec![0.; order(l.name()).len()])
            .collect();
        let still = BaseState::stationary(Se3::identity());
        let none = Lumping {
            link: String::new(),
            offset_m: 0.,
            turn_rad: 0.,
        };
        let mut gap = Gap {
            worst_offset: none.clone(),
            worst_turn: none,
            deepest_skin_mm: 0.,
            deepest_skin_s: 0.,
            deepest_skin_link: String::new(),
        };
        let owners = self.skin_links();
        let mut keys = Vec::with_capacity(fall.positions.len());
        for (q, instant) in fall.positions.iter().zip(&fall.instants) {
            let mut pose = Pose {
                support: Support::Free,
                ..Pose::default()
            };
            let mut at = 0;
            for (link, before) in links.iter().zip(&mut before) {
                let joint = link.joint();
                let here = &q[at..at + joint.qpos_count()];
                at += joint.qpos_count();
                let find = |name: &str| -> &Coordinate {
                    self.kept
                        .iter()
                        .find(|c| {
                            c.link == link.name() && c.control.rsplit('.').next() == Some(name)
                        })
                        .expect("the order names kept controls")
                };
                match joint.kind() {
                    JointKind::Free => {
                        pose.rotation_xyzw = Some([here[4], here[5], here[6], here[3]]);
                    }
                    JointKind::Revolute => {
                        let c = self
                            .kept
                            .iter()
                            .find(|c| c.link == link.name())
                            .expect("a hinge has a control");
                        set(&mut pose, c, here[0])?;
                    }
                    _ => {
                        let named: Vec<&Coordinate> =
                            order(link.name()).iter().map(|n| find(n)).collect();
                        let target =
                            So3::try_from_quat(crate::passive::quat(here)).map_err(refused)?;
                        *before = fit(&turns(&named), target, before)?;
                        for (c, x) in named.iter().zip(before.iter()) {
                            set(&mut pose, c, *x)?;
                        }
                    }
                }
            }
            envelope(&mut pose)?;
            // The pelvis goes where the solver has it.
            let root = self.bones[0].carrier;
            let frame = self.body.pose(&pose)?;
            let shift: Point = std::array::from_fn(|i| q[i] - frame.heads()[root][i]);
            pose.translation_m = shift;
            let speed = vec![0.; self.model.dof_count()];
            let placed = forward_kinematics(&self.model, still, q, &speed)
                .map_err(refused)?
                .world_from_link;
            for side in ["left", "right"] {
                for (controls, ends) in LIMBS {
                    self.shift(&mut pose, side, controls, ends, &placed)?;
                }
                self.aim_hand(&mut pose, side, &placed)?;
            }
            let frame = self.body.pose(&pose)?;
            for ((bone, link), at) in self.bones.iter().zip(links).zip(&placed) {
                let com = at
                    .transform_point(link.inertia().center_of_mass())
                    .map_err(refused)?;
                let rig = compose(turn(&frame, bone.carrier)?, bone.zero.inverse())?;
                let here = Lumping {
                    link: link.name().into(),
                    offset_m: (com - crate::centre(self.body, &frame, bone)?).norm(),
                    turn_rad: compose(at.rotation().inverse(), rig)?.log().angular.norm(),
                };
                if here.offset_m > gap.worst_offset.offset_m {
                    gap.worst_offset = here.clone();
                }
                if here.turn_rad > gap.worst_turn.turn_rad {
                    gap.worst_turn = here;
                }
            }
            for (p, link) in self.body.skin_frame(&frame)?.iter().zip(&owners) {
                if -1e3 * p[2] > gap.deepest_skin_mm {
                    gap.deepest_skin_mm = -1e3 * p[2];
                    gap.deepest_skin_s = instant.time_s;
                    gap.deepest_skin_link = links[*link].name().into();
                }
            }
            keys.push(Key {
                time_s: instant.time_s,
                pose,
            });
        }
        let clip = Clip {
            keys,
            easing: Easing::Linear,
            note: Some(fall.qualification.into()),
            ..Clip::default()
        };
        clip.validate()?;
        Ok((clip, gap))
    }
}

/// Write one control, given the turn of its link.
fn set(pose: &mut Pose, c: &Coordinate, turn: f64) -> Result<()> {
    // Rounded, because a limit that went through radians comes back a hair outside itself.
    let degrees = (turn / c.gain).clamp(c.min_rad, c.max_rad).to_degrees();
    pose.set(&c.control, (degrees * 1e9).round() / 1e9)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turns() -> [Turn; 3] {
        // The hip: turnout, flexion and abduction.
        let turn = |axis, lo: f64, hi: f64| Turn {
            axis,
            lo: lo.to_radians(),
            hi: hi.to_radians(),
        };
        [
            turn(Vec3::new(0., 0., 1.), -25., 50.),
            turn(Vec3::new(-1., 0., 0.), -20., 120.),
            turn(Vec3::new(0., -1., 0.), -15., 45.),
        ]
    }

    fn product(x: &[f64]) -> So3 {
        turns().iter().zip(x).fold(So3::identity(), |q, (t, x)| {
            compose(q, about(t.axis, *x).unwrap()).unwrap()
        })
    }

    fn miss(x: &[f64], target: So3) -> f64 {
        let off = compose(product(x).inverse(), target).unwrap();
        off.log().angular.norm()
    }

    #[test]
    fn angles_inside_the_limits_come_back_as_the_same_turn() {
        for deg in [
            [10., 30., 5.],
            [-20., 88., 40.],
            [45., 115., -10.],
            [0., 90., 0.],
        ] {
            let x = deg.map(f64::to_radians);
            let got = fit(&turns(), product(&x), &[0.; 3]).unwrap();
            assert!(miss(&got, product(&x)) < 2e-3, "{deg:?} {got:?}");
        }
    }

    #[test]
    fn a_turn_outside_the_limits_gets_the_closest_one_inside() {
        let outside = product(&[80., 20., 0.].map(f64::to_radians));
        let got = fit(&turns(), outside, &[0.; 3]).unwrap();
        for (x, t) in got.iter().zip(turns()) {
            assert!(*x >= t.lo && *x <= t.hi, "{got:?}");
        }
        let best = miss(&got, outside);
        assert!(best > 0.1);
        // No neighbour inside the limits is closer.
        for i in 0..3 {
            for d in [-0.02, 0.02] {
                let mut other = got.clone();
                other[i] = (other[i] + d).clamp(turns()[i].lo, turns()[i].hi);
                assert!(miss(&other, outside) > best - 1e-3, "{i} {d}");
            }
        }
    }
}
