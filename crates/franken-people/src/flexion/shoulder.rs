//! Reaching forward turns the arm through more than a right angle against the chest, and blending
//! two positions of the skin cuts across that turn. At three elevations let the skin between chest
//! and arm go around the shoulder instead. Muscle fills the hollow that this leaves above the arm,
//! and squeezed skin spreads along the fold. Pull each displacement back through the skinning
//! transform for glTF and native use.
use super::Pair;
use crate::{
    Body, Frame, Point, Side,
    basis::Region,
    math::{Q, add, arc, axis, compose, cross, dist, dot, length, mix, mul, rot, sub, unit},
    rig::{collar, inverse},
    shape::smooth,
};
use std::ops::Range;

/// Elevations of the arm at which the skin is fitted, in degrees.
pub(super) const REACH: [f64; 3] = [100., 126., 150.];
const OUT_DEG: f64 = 6.;
const DOWN: Point = [0., 0., -1.];
const BASIS: [Point; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];

fn direction(body: &Body, joint: usize) -> Point {
    unit(sub(
        body.joints[joint + 2].head_m,
        body.joints[joint].head_m,
    ))
}

pub(super) fn weights(body: &Body, frame: &Frame, joint: usize) -> [f64; REACH.len()] {
    // Measure the upper arm in chest space, independent of arm twist,
    // backbone flexion and the placement of the whole body.
    let local = compose(frame.local[joint - 2], frame.local[joint]);
    let [x, y, z] = rot(local, direction(body, joint));
    let lift = (-y).atan2(-z).to_degrees();
    let out = x.abs().min(1.).asin().to_degrees();
    let gain = smooth(out, 55., 20.) * smooth(-y, 0., 0.08);
    let mut previous = 30.;
    let [a, b, c] = REACH.map(|angle| {
        // Avoid exporting an extra target for round-off at a shared knot.
        let t = if lift <= previous + 1e-12 {
            0.
        } else if lift >= angle - 1e-12 {
            1.
        } else {
            (lift - previous) / (angle - previous)
        };
        previous = angle;
        // What blending cuts off grows faster than the angle.
        gain * if angle == REACH[0] { t.powf(1.6) } else { t }
    });
    [a - b, b - c, c]
}

/// The shift before skinning that becomes `shift` after it. `columns` hold the blended turn.
fn pull_back([a, b, c]: [Point; 3], shift: Point) -> Point {
    let det = dot(a, cross(b, c));
    [cross(b, c), cross(c, a), cross(a, b)].map(|v| dot(shift, v) / det)
}

/// Chest-to-clavicle inverse and upper arm rotation for a reach knot.
pub(crate) fn reference(body: &Body, side: Side, key: usize) -> (Q, Q) {
    let joint = side.arm();
    let lift = REACH[key];
    let (shrug, _) = collar(lift.hypot(OUT_DEG));
    let lateral = [0., -side.sign(), 0.];
    let rest = inverse(axis(lateral, shrug));
    let upper = compose(axis(BASIS[0], -lift), axis(lateral, OUT_DEG));
    let relative = compose(compose(rest, upper), arc(direction(body, joint), DOWN));
    (rest, relative)
}

struct Sample {
    index: usize,
    columns: [Point; 3],
    /// Where blending puts the point and where it should go, seen from the shoulder.
    blended: Point,
    point: Point,
    /// Part of the skin that the arm holds.
    held: f64,
}

/// One neighbour of a sample, its part in the mean of all and the length of the edge.
type Link = (usize, f64, f64);

/// Let shared skin settle between arm and chest. `Fill` raises hollows and leaves what bulges, as
/// muscle does. `Even` evens out only what is squeezed.
#[derive(Clone, Copy, PartialEq)]
enum Settle {
    Fill,
    Even,
}

fn settle(samples: &mut [Sample], rings: &[Vec<Link>], faces: &[[usize; 3]], how: Settle) {
    let mut rate = vec![0.; samples.len()];
    for (i, ring) in rings.iter().enumerate().filter(|(_, r)| !r.is_empty()) {
        rate[i] = match how {
            Settle::Fill => 1.,
            Settle::Even => (ring.iter())
                .map(|&(j, _, size)| dist(samples[i].point, samples[j].point) / size)
                .fold(0., |most, stretch| {
                    f64::max(most, smooth(stretch, 1.05, 0.7))
                }),
        };
    }
    // Take in three rows around the patch and blur its edge.
    for step in 0..7 {
        let last = rate.clone();
        for (i, ring) in rings.iter().enumerate() {
            rate[i] = if step < 3 {
                (ring.iter()).fold(last[i], |most, &(j, ..)| most.max(0.8 * last[j]))
            } else {
                0.5 * last[i] + 0.5 * ring.iter().map(|&(j, part, _)| part * last[j]).sum::<f64>()
            };
        }
    }
    // The arm itself keeps its shape.
    for (rate, sample) in rate.iter_mut().zip(&*samples) {
        *rate *= smooth(sample.held, 1., 0.7);
    }
    let mut out = vec![[0.; 3]; samples.len()];
    let passes = if how == Settle::Fill { 70 } else { 120 };
    for pass in 0..passes {
        if how == Settle::Fill && pass % 5 == 0 {
            out.fill([0.; 3]);
            for face in faces {
                let [a, b, c] = face.map(|i| samples[i].point);
                let n = cross(sub(b, a), sub(c, a));
                for &i in face {
                    out[i] = add(out[i], n);
                }
            }
            for n in out.iter_mut().filter(|n| length(**n) > 0.) {
                *n = unit(*n);
            }
        }
        for (i, ring) in rings.iter().enumerate().filter(|(i, _)| rate[*i] > 0.) {
            let middle = (ring.iter()).fold([0.; 3], |sum, &(j, part, _)| {
                add(sum, mul(samples[j].point, part))
            });
            let mut step = mul(sub(middle, samples[i].point), rate[i]);
            if how == Settle::Fill {
                step = sub(step, mul(out[i], dot(step, out[i]).min(0.)));
            }
            samples[i].point = add(samples[i].point, step);
        }
    }
}

pub(super) fn fit(body: &Body, key: usize) -> Pair {
    let mut pair = Pair::default();
    for (side, rows) in [Side::Left, Side::Right].into_iter().zip(&mut pair.0) {
        let joint = side.arm();
        let shoulder = body.joints[joint].head_m;
        let offset = sub(shoulder, body.joints[joint - 2].head_m);
        let (rest, relative) = reference(body, side, key);
        let spin = [relative.x, relative.y, relative.z];
        let turn = 2. * relative.w.clamp(-1., 1.).acos().to_degrees();
        let arm = BASIS.map(|v| rot(relative, v));
        let torso = BASIS.map(|v| rot(rest, v));
        let origin = sub(rot(rest, offset), offset);
        let mut samples = Vec::new();
        let mut slot = vec![usize::MAX; body.vertices.len()];
        for (i, row) in body.skin().iter().enumerate() {
            if !matches!(body.basis.regions[i], Region::Arm | Region::Body)
                || body.basis.points[i][0] * side.sign() <= 0.
            {
                continue;
            }
            let part = |of: Range<usize>| -> f64 {
                (row.joints.iter().zip(row.weights))
                    .filter(|(j, _)| of.contains(&usize::from(**j)))
                    .map(|(_, w)| w)
                    .sum()
            };
            // The elbow stays straight on the reference bend. Account for the
            // trunk, which the clavicle turns against.
            let clavicle = part(joint - 2..joint - 1);
            let held = part(joint..joint + 24);
            let blend = |v, a, t| {
                let root = 1. - clavicle - held;
                add(mul(v, clavicle), add(mul(a, held), mul(t, root)))
            };
            let p = sub(body.vertices[i], shoulder);
            let raised = rot(relative, p);
            let blended = blend(p, raised, add(rot(rest, p), origin));
            let both = clavicle + held;
            let mut point = blended;
            if clavicle > 0. && held > 0. {
                let share = held / both;
                let curve = rot(axis(spin, share * turn), p);
                point = add(point, mul(sub(curve, mix(p, raised, share)), both));
            }
            slot[i] = samples.len();
            samples.push(Sample {
                index: i,
                columns: std::array::from_fn(|k| blend(BASIS[k], arm[k], torso[k])),
                blended,
                point,
                held,
            });
        }
        // Every edge has two faces. Each of them names one of its two directions.
        let shared = |i: usize| (0.02..0.999).contains(&samples[i].held);
        let mut rings = vec![Vec::new(); samples.len()];
        let mut faces = Vec::new();
        for face in body.triangles() {
            let face @ [a, b, c] = face.map(|i| slot[i as usize]);
            if face.contains(&usize::MAX) || !face.into_iter().any(shared) {
                continue;
            }
            faces.push(face);
            for (i, j) in [(a, b), (b, c), (c, a)] {
                if shared(i) {
                    let [p, q] = [i, j].map(|i| body.vertices[samples[i].index]);
                    let size = dist(p, q).max(5e-4);
                    rings[i].push((j, 1. / size, size));
                }
            }
        }
        for ring in &mut rings {
            let total: f64 = ring.iter().map(|&(_, pull, _)| pull).sum();
            ring.iter_mut().for_each(|(_, pull, _)| *pull /= total);
        }
        settle(&mut samples, &rings, &faces, Settle::Fill);
        settle(&mut samples, &rings, &faces, Settle::Even);
        for s in samples {
            let shift = sub(s.point, s.blended);
            if length(shift) > 1e-6 {
                rows.push((s.index as u32, pull_back(s.columns, shift)));
            }
        }
    }
    pair
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Pose, parse};

    /// Area of the arm alone, cut square to the upper arm at a share of its length.
    fn section(body: &Body, skin: &[Point], heads: &[Point], side: Side, share: f64) -> f64 {
        let joint = side.arm();
        let bone = sub(heads[joint + 2], heads[joint]);
        let (way, at) = (unit(bone), add(heads[joint], mul(bone, share)));
        let mut twice = 0.;
        for face in body.triangles() {
            let face = face.map(|i| i as usize);
            if face.iter().any(|&i| {
                body.basis.regions[i] != Region::Arm || body.vertices[i][0] * side.sign() < 0.
            }) {
                continue;
            }
            let p = face.map(|i| sub(skin[i], at));
            let d = p.map(|v| dot(v, way));
            let mut ends = [None; 2];
            for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                if (d[i] > 0.) != (d[j] > 0.) {
                    ends[usize::from(d[i] > 0.)] = Some(mix(p[i], p[j], d[i] / (d[i] - d[j])));
                }
            }
            if let [Some(a), Some(b)] = ends {
                twice += dot(cross(a, b), way);
            }
        }
        twice.abs() / 2.
    }

    /// With the collarbone holding skin down to half the arm, a hanging arm kept 65 to 87 percent
    /// of these sections, an arm at 118 degrees in front 26 to 63 and one at 135 degrees to the
    /// side 114 to 156.
    #[test]
    fn an_arm_keeps_its_section_wherever_it_points() {
        const WAYS: [&[&str]; 9] = [
            &[],
            &["abduct=0"],
            &["shoulder=-35"],
            &["shoulder=55"],
            &["shoulder=100"],
            &["shoulder=150"],
            &["abduct=80"],
            &["abduct=150"],
            &["shoulder=60", "abduct=60", "arm_twist=30"],
        ];
        let check = |desc: &str| {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let rest: Vec<_> = b.joints.iter().map(|j| j.head_m).collect();
            for way in WAYS {
                let mut pose = Pose::preset("stand").unwrap();
                for (side, edit) in ["left", "right"]
                    .iter()
                    .flat_map(|s| way.iter().map(move |e| (s, e)))
                {
                    pose.edit(&format!("{side}.{edit}")).unwrap();
                }
                let frame = b.pose(&pose).unwrap();
                let skin = b.skin_frame(&frame).unwrap();
                for side in [Side::Left, Side::Right] {
                    for (share, off) in [(0.5, 0.1), (0.6, 0.04), (0.7, 0.04)] {
                        let kept = section(&b, &skin, frame.heads(), side, share)
                            / section(&b, &b.vertices, &rest, side, share);
                        assert!((kept - 1.).abs() < off, "{desc} {way:?} {share} {kept}");
                    }
                }
            }
        };
        std::thread::scope(|s| {
            for desc in [
                "28y man 180cm 78kg",
                "28y woman 175cm 50kg",
                "28y man 178cm 130kg",
                "28y man 178cm 78kg 8% body fat",
                "8y boy 128cm 26kg",
            ] {
                s.spawn(move || check(desc));
            }
        });
    }

    /// Blending alone cuts across the turn and draws the shoulder in. How much of its distance
    /// from the joint does the nearest tenth of the skin keep, with the fields and without?
    #[test]
    fn a_reaching_shoulder_stays_full() {
        let b = Body::fit(&parse("28y man 180cm 78kg").unwrap()).unwrap();
        for (key, angle) in REACH.into_iter().enumerate() {
            let mut pose = Pose::preset("stand").unwrap();
            pose.edit(&format!("left.shoulder={angle}")).unwrap();
            pose.edit(&format!("left.abduct={OUT_DEG}")).unwrap();
            let frame = b.pose(&pose).unwrap();
            let mut blended = frame.clone();
            // The fields follow the local turns. The skin follows the world ones.
            blended.local.fill(Q::identity());
            let moved = fit(&b, key);
            let [full, thin] = [&frame, &blended].map(|frame| {
                let skin = b.skin_frame(frame).unwrap();
                let mut kept: Vec<_> = (moved.0[0].iter().map(|&(i, _)| i as usize))
                    .filter(|&i| b.basis.regions[i] == Region::Arm)
                    .map(|i| {
                        dist(skin[i], frame.heads()[50]) / dist(b.vertices[i], b.joints[50].head_m)
                    })
                    .collect();
                assert!(kept.len() > 1000);
                kept.sort_by(f64::total_cmp);
                kept[kept.len() / 10]
            });
            println!("{angle} {full} {thin}");
            assert!(full > 0.7 && full > thin + 0.1, "{angle} {full} {thin}");
        }
    }
}
