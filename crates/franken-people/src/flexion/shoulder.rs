//! A forward reach can fold the armpit back into the front of the shoulder.
//! Shape the sweep in the clavicle frame at three elevations and pull each
//! displacement back through the skinning transform for glTF and native use.
use super::Pair;
use crate::{
    Body, Frame, Point, Side,
    basis::Region,
    math::{Q, add, arc, axis, compose, cross, dot, mix, mul, rot, sub, unit},
    rig::{collar, inverse},
    shape::smooth,
};

// Reference elevation and fraction of the circular path to recover where
// linear blending would collapse the upper arm. These are surface controls.
pub(super) const REACH: [(f64, f64); 3] = [(118., 0.18), (136., 0.32), (150., 0.415)];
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
    let mut previous = 35.;
    let [a, b, c] = REACH.map(|(angle, _)| {
        // Avoid exporting an extra target for round-off at a shared knot.
        let t = if lift <= previous + 1e-12 {
            0.
        } else if lift >= angle - 1e-12 {
            1.
        } else {
            (lift - previous) / (angle - previous)
        };
        previous = angle;
        gain * t
    });
    [a - b, b - c, c]
}

struct Sample {
    index: usize,
    columns: [Point; 3],
    point: Point,
    shift: Point,
    seam: f64,
}

impl Sample {
    fn bind(&self, shift: Point) -> Point {
        let [a, b, c] = self.columns;
        let det = dot(a, cross(b, c));
        [cross(b, c), cross(c, a), cross(a, b)].map(|v| dot(shift, v) / det)
    }
}

/// Chest-to-clavicle inverse and upper arm rotation for a reach knot.
pub(crate) fn reference(body: &Body, side: Side, key: usize) -> (Q, Q) {
    let joint = side.arm();
    let lift = REACH[key].0;
    let (shrug, _) = collar(lift.hypot(OUT_DEG));
    let lateral = [0., -side.sign(), 0.];
    let rest = inverse(axis(lateral, shrug));
    let upper = compose(axis(BASIS[0], -lift), axis(lateral, OUT_DEG));
    let relative = compose(compose(rest, upper), arc(direction(body, joint), DOWN));
    (rest, relative)
}

pub(super) fn fit(body: &Body, key: usize) -> Pair {
    let roundness = REACH[key].1;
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
        let mut index = vec![usize::MAX; body.vertices.len()];
        for (i, row) in body.skin().iter().enumerate() {
            if !matches!(body.basis.regions[i], Region::Arm | Region::Body) {
                continue;
            }
            let [x, y, z] = body.basis.points[i].map(|v| v * 1000.);
            if x * side.sign() <= 0. || z < 1100. {
                continue;
            }
            let link = |j: usize| {
                row.joints
                    .iter()
                    .position(|&k| usize::from(k) == j)
                    .map_or(0., |k| row.weights[k])
            };
            let clavicle = link(joint - 2);
            let upper = clavicle + link(joint + 1);
            if upper == 0. {
                continue;
            }
            // The arm and trunk meet in a single sewn ring. Follow the
            // original oblique arm axis across both sides of the join.
            let r = x.abs();
            let front = 0.74
                * smooth(r, 95., 195.)
                * smooth(r, 354., 224.)
                * smooth(z, 1145., 1315.)
                * smooth(y, 87., 40.);
            let height = z - (r - 187.);
            let old = clavicle / upper;
            let share = old + front * (smooth(height, 750., 1860.) - old);
            let p = sub(body.vertices[i], shoulder);
            let raised = rot(relative, p);
            let chord = mix(raised, p, share);
            let curve = rot(axis(spin, (1. - share) * turn), p);
            let outward = roundness * smooth(r, 193., 246.);
            let shift = if old == share && (old == 1. || old == 0.) {
                [0.; 3]
            } else {
                mul(sub(mix(chord, curve, outward), mix(raised, p, old)), upper)
            };
            // The elbow stays straight on the reference bend. Account
            // for trunk influences and the separate clavicle pivot.
            let root = 1. - upper - link(joint + 2) - link(joint + 3);
            let blend = |v, a, t| {
                add(
                    mul(v, clavicle),
                    add(mul(a, 1. - clavicle - root), mul(t, root)),
                )
            };
            let point = blend(p, raised, add(rot(rest, p), origin));
            let columns = std::array::from_fn(|k| blend(BASIS[k], arm[k], torso[k]));
            let seam = 0.65
                * smooth(r, 96., 145.)
                * smooth(r, 215., 188.)
                * smooth(y, -12., -46.)
                * smooth(z, 1300., 1360.)
                * smooth(z, 1520., 1470.);
            index[i] = samples.len();
            samples.push(Sample {
                index: i,
                columns,
                point: add(point, shift),
                shift,
                seam,
            });
        }
        // Share tension across the irregular triangles at the anterior join.
        // One oriented edge per incident face visits each neighbour once.
        let mut neighbours = vec![Vec::new(); samples.len()];
        for &[i, j, k] in body.triangles() {
            for (i, j) in [(i, j), (j, k), (k, i)] {
                let a = index[i as usize];
                let b = index[j as usize];
                if a != usize::MAX && b != usize::MAX && samples[a].seam > 0. {
                    neighbours[a].push(b);
                }
            }
        }
        let mut changes = vec![[0.; 3]; samples.len()];
        for _ in 0..2 {
            for (i, ring) in neighbours.iter().enumerate() {
                if ring.is_empty() {
                    continue;
                }
                let sum = ring.iter().fold([0.; 3], |p, &j| add(p, samples[j].point));
                let mean = mul(sum, 1. / ring.len() as f64);
                changes[i] = mul(sub(mean, samples[i].point), samples[i].seam);
            }
            for (s, &change) in samples.iter_mut().zip(&changes) {
                s.point = add(s.point, change);
                s.shift = add(s.shift, change);
            }
        }
        for s in samples {
            if s.shift != [0.; 3] {
                rows.push((s.index as u32, s.bind(s.shift)));
            }
        }
    }
    pair
}
