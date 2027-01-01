//! Normal morphs for the same pose channels as the surface.
//! A blend of joint rotations misses the spatial change of weights across a fold.
//! Measure the normals *after* skinning the reference bends, then express them
//! before skinning so an ordinary glTF viewer can reproduce them.
use crate::{
    Body, Frame, JOINTS, Point, Side, Support,
    basis::Region,
    flexion::{
        BREATH, COLLAR, ELBOW, FLANK, KNUCKLE, NAMES, REACH, ROLL, TURN, elbow_reference,
        flank_reference, knee_knots, reach_reference, rolled,
    },
    math::{Q, add, axis, cross, dot, mul, normals, rot, sub, unit},
    rig::{TRUNK, inverse},
    shape::smooth,
};

const X: Point = [1., 0., 0.];
const BASIS: [Point; 3] = [X, [0., 1., 0.], [0., 0., 1.]];

/// A normal attribute undergoes the same linear blend of rotations as a
/// direction. Solve that system for the attribute to store. The reference
/// arcs stay short of a half turn, so the determinant is positive and
/// cancels on normalization.
fn pull([a, b, c]: [Point; 3], n: Point) -> Point {
    unit([cross(b, c), cross(c, a), cross(a, b)].map(|v| dot(n, v)))
}

impl Body {
    fn normal_delta(&self, frame: &Frame, rest: &[Point]) -> Vec<Point> {
        let posed = self
            .skin_frame(frame)
            .expect("reference frame of this body");
        let columns: Vec<_> = frame
            .world
            .iter()
            .map(|&q| BASIS.map(|e| rot(q, e)))
            .collect();
        let mut field = normals(&posed, self.triangles());
        for ((n, row), &base) in field.iter_mut().zip(self.skin()).zip(rest) {
            let mut axes = [[0.; 3]; 3];
            for (joint, weight) in row.joints.into_iter().zip(row.weights) {
                if weight == 0. {
                    break;
                }
                for (axis, v) in axes.iter_mut().zip(columns[usize::from(joint)]) {
                    *axis = add(*axis, mul(v, weight));
                }
            }
            *n = sub(pull(axes, *n), base);
        }
        field
    }

    /// Use bilateral reference poses and split the corrections in material
    /// space. Bending one knee never changes the other knee's shading.
    pub(super) fn normal_targets(&self, active: &[usize], mut emit: impl FnMut(usize, &[Point])) {
        let rest = self.rest_normals();
        let used = |pair: [usize; 2]| pair.iter().any(|i| active.contains(i));
        let mut split = |pair: [usize; 2], field: &[Point], pelvis: bool| {
            let mut delta = vec![[0.; 3]; field.len()];
            for (side, channel) in pair.into_iter().enumerate() {
                if !active.contains(&channel) {
                    continue;
                }
                for (i, (&n, d)) in field.iter().zip(&mut delta).enumerate() {
                    let [x, _, z] = self.basis.points[i];
                    let share = if pelvis {
                        let left = smooth(x, -0.08, 0.08);
                        // Only carry spinal rotation through the waist, never
                        // into the chest or a passing arm.
                        if matches!(self.basis.regions[i], Region::Leg | Region::Body) {
                            [left, 1. - left][side] * smooth(z, 0.4, 0.58) * smooth(z, 1.275, 1.09)
                        } else {
                            0.
                        }
                    } else if usize::from(x < 0.) == side {
                        1.
                    } else {
                        0.
                    };
                    // Rigid regions differ only by round-off from recomputing
                    // their triangle normals. Keep the GLB targets sparse.
                    *d = if dot(n, n) <= 1e-20 {
                        [0.; 3]
                    } else {
                        mul(n, share)
                    };
                }
                emit(channel, &delta);
            }
        };

        // The knee's first channel stays active all the way to the final
        // knot. Later channels add only the residual at their own knot.
        if used([1, 3]) {
            let [a, b, c] = knee_knots();
            let knee = |s: f64| {
                let mut local = vec![Q::identity(); JOINTS];
                for joint in [4, 24] {
                    local[joint] = axis(X, 2. * s.asin().to_degrees());
                }
                self.normal_delta(&self.forward(local, Support::Free, [0.; 3]), &rest)
            };
            let mut first = knee(a);
            for d in &mut first {
                *d = mul(*d, 1. / a);
            }
            split([1, 3], &first, false);
            if used([4, 5]) {
                let mut second = knee(b);
                for (d, &p) in second.iter_mut().zip(&first) {
                    *d = sub(*d, mul(p, b));
                }
                split([4, 5], &second, false);
                if used([6, 7]) {
                    let mut last = knee(c);
                    for ((d, p), q) in last.iter_mut().zip(first).zip(second) {
                        *d = sub(sub(*d, mul(p, c)), q);
                    }
                    split([6, 7], &last, false);
                }
            }
        }

        if used([0, 2]) || used([8, 9]) {
            let hip = |angle: f64, spine: f64| {
                let mut local = vec![Q::identity(); JOINTS];
                for joint in [2, 22] {
                    local[joint] = axis(X, -angle);
                }
                for (joint, share) in TRUNK {
                    local[joint] = axis(X, spine * share);
                }
                self.forward(local, Support::Free, [0.; 3])
            };
            // The adult driver begins before the groin channel engages.
            // Measure it at that onset. Fade it with the adult driver, so
            // a small age weight cannot amplify the stored normal deltas.
            let mut first = Vec::new();
            if used([0, 2]) {
                let frame = hip(48., 0.);
                let factor = self.shape.adult / self.flexion_weights(&frame)[0];
                first = self.normal_delta(&frame, &rest);
                for d in &mut first {
                    *d = mul(*d, factor);
                }
                split([0, 2], &first, true);
            }
            if used([8, 9]) {
                // In the deep bend both thighs turn under an inclined trunk.
                let frame = hip(112., 18.);
                let weights = self.envelope_weights(&frame);
                let mut second = self.normal_delta(&frame, &rest);
                for (i, d) in second.iter_mut().enumerate() {
                    if !first.is_empty() {
                        *d = sub(*d, mul(first[i], weights[0]));
                    }
                    *d = mul(*d, 1. / weights[8]);
                }
                split([8, 9], &second, true);
            }
        }

        // Measure the turn at the inner end of the clavicle first.
        // A forward reach also drives that turn. Keep only the additional
        // normal change in the arm channel.
        for (k, first) in (REACH..FLANK).step_by(2).enumerate() {
            let arm = [first, first + 1];
            let collar = [COLLAR + 2 * k, COLLAR + 2 * k + 1];
            if !used(arm) && !used(collar) {
                continue;
            }
            let reference = |lift: bool| {
                let mut local = vec![Q::identity(); JOINTS];
                for side in [Side::Left, Side::Right] {
                    let (back, upper) = reach_reference(self, side, k);
                    local[side.arm() - 2] = inverse(back);
                    if lift {
                        local[side.arm()] = upper;
                    }
                }
                let frame = self.forward(local, Support::Free, [0.; 3]);
                self.normal_delta(&frame, &rest)
            };
            let inner = reference(false);
            if used(collar) {
                split(collar, &inner, false);
            }
            if used(arm) {
                let mut extra = reference(true);
                for (n, base) in extra.iter_mut().zip(inner) {
                    *n = sub(*n, base);
                }
                split(arm, &extra, false);
            }
        }
        for first in std::iter::once(FLANK).chain((ELBOW..ROLL).step_by(2)) {
            let pair = [first, first + 1];
            if used(pair) {
                let mut local = vec![Q::identity(); JOINTS];
                for side in [Side::Left, Side::Right] {
                    if first == FLANK {
                        let (back, upper) = flank_reference(self, side);
                        local[side.arm() - 2] = inverse(back);
                        local[side.arm()] = upper;
                    } else {
                        local[side.arm() + 2] = elbow_reference(self, side, (first - ELBOW) / 2);
                    }
                }
                let frame = self.forward(local, Support::Free, [0.; 3]);
                split(pair, &self.normal_delta(&frame, &rest), false);
            }
        }

        // The bend already supplies the normals for the neutral arm.
        // Add only what the two forearm joints change when the palm
        // turns. Subtract the same bend with zero turn, even in the
        // straight arm, whose bind pose has a small bend of its own.
        for (station, start) in (ROLL..KNUCKLE[0]).step_by(6).enumerate() {
            let bent = |degrees| {
                let mut local = vec![Q::identity(); JOINTS];
                for side in [Side::Left, Side::Right] {
                    let joint = side.arm() + 2;
                    local[joint..joint + 2].copy_from_slice(&rolled(self, side, station, degrees));
                }
                let pose = self.forward(local, Support::Free, [0.; 3]);
                self.normal_delta(&pose, &rest)
            };
            let arc = [start + 4, start + 5];
            let mut neutral = None;
            let mut correction = used(arc).then(|| vec![[0.; 3]; rest.len()]);
            for (i, turn) in TURN.into_iter().enumerate() {
                let first = start + 2 * i;
                let pair = [first, first + 1];
                if used(pair) || correction.is_some() {
                    let base = neutral.get_or_insert_with(|| bent(0.));
                    let mut normals = bent(turn);
                    for (d, &n) in normals.iter_mut().zip(base.iter()) {
                        *d = sub(*d, n);
                    }
                    if let Some(field) = &mut correction {
                        for (value, &n) in field.iter_mut().zip(&normals) {
                            *value = sub(*value, mul(n, 0.5));
                        }
                    }
                    split(pair, &normals, false);
                }
            }
            if let Some(field) = correction {
                split(arc, &field, false);
            }
        }

        if used(KNUCKLE) {
            // Sample the same four curled fingers as the skin corrective.
            // A separate thumb rotation should not be baked into this field.
            let mut local = vec![Q::identity(); JOINTS];
            let grip = crate::hand::Digits {
                thumb: [0.; 4],
                fingers: [[72., 90., 58.5]; 4],
            };
            for side in [Side::Left, Side::Right] {
                self.bend_digits(side, &grip, &mut local);
            }
            let pose = self.forward(local, Support::Free, [0.; 3]);
            split(KNUCKLE, &self.normal_delta(&pose, &rest), false);
        }

        for channel in BREATH {
            if active.contains(&channel) {
                // The normals of half a litre, a usual breath, for a weight of one litre.
                let mut weights = [0.; NAMES.len()];
                weights[channel] = 0.5;
                let mut field = normals(&self.envelope_bind(weights), self.triangles());
                for (n, &base) in field.iter_mut().zip(&rest) {
                    let d = mul(sub(*n, base), 2.);
                    *n = if dot(d, d) <= 1e-20 { [0.; 3] } else { d };
                }
                emit(channel, &field);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_CHILD, math::dist, parse};

    #[test]
    fn slender_arms_keep_outward_normals_during_combined_flexion() {
        let subject = parse("28y woman 187.96cm 55kg 18% body fat").unwrap();
        let body = Body::fit(&subject).unwrap();
        for preset in ["squat", "violin"] {
            let frame = body.pose(&crate::Pose::preset(preset).unwrap()).unwrap();
            let weights = body.envelope_weights(&frame);
            let active: Vec<_> = (0..NAMES.len()).filter(|&i| weights[i] != 0.).collect();
            let mut shading = body.rest_normals();
            body.normal_targets(&active, |i, field| {
                for (n, &d) in shading.iter_mut().zip(field) {
                    *n = add(*n, mul(d, weights[i]));
                }
            });
            let geometry = normals(&body.skin_frame(&frame).unwrap(), body.triangles());
            let mut sides = [0; 2];
            for (i, row) in body.skin().iter().enumerate() {
                if body.basis.regions[i] != Region::Arm {
                    continue;
                }
                let (joints, shares) = row.compact();
                let mut direction = [0.; 3];
                for (j, share) in joints.into_iter().zip(shares) {
                    let v = rot(frame.world[usize::from(j)], shading[i]);
                    direction = add(direction, mul(v, share));
                }
                assert!(dot(direction, geometry[i]) > 0., "{preset} at point {i}");
                sides[usize::from(body.basis.points[i][0] < 0.)] += 1;
            }
            assert!(sides.iter().all(|&n| n > 1000));
        }
    }

    #[test]
    fn a_forward_reach_adds_the_clavicle_normal_once() {
        let body = Body::fit(&parse(EXAMPLE_CHILD).unwrap()).unwrap();
        let rest = body.rest_normals();
        let mut local = vec![Q::identity(); JOINTS];
        for side in [Side::Left, Side::Right] {
            let (back, upper) = reach_reference(&body, side, 1);
            local[side.arm() - 2] = inverse(back);
            local[side.arm()] = upper;
        }
        let frame = body.forward(local, Support::Free, [0.; 3]);
        let full = body.normal_delta(&frame, &rest);
        let mut combined = vec![[0.; 3]; full.len()];
        let mut count = 0;
        body.normal_targets(
            &[REACH + 2, REACH + 3, COLLAR + 2, COLLAR + 3],
            |_, field| {
                count += 1;
                for (n, &d) in combined.iter_mut().zip(field) {
                    *n = add(*n, d);
                }
            },
        );
        assert_eq!(count, 4);
        for (a, b) in combined.into_iter().zip(full) {
            assert!(dist(a, b) < 1e-8);
        }
    }

    #[test]
    fn each_knee_knot_recovers_the_posed_triangle_normals_on_its_own_side() {
        let body = Body::fit(&parse(EXAMPLE_CHILD).unwrap()).unwrap();
        let rest = body.rest_normals();
        let active = [1, 3, 4, 5, 6, 7];
        let mut fields: [Vec<Point>; NAMES.len()] = std::array::from_fn(|_| Vec::new());
        body.normal_targets(&active, |i, values| {
            assert!(fields[i].is_empty());
            fields[i] = values.to_vec();
        });
        for (side, joint) in [4, 24].into_iter().enumerate() {
            for angle in [60., 116., 130.] {
                let mut local = vec![Q::identity(); JOINTS];
                local[joint] = axis(X, angle);
                let frame = body.forward(local, Support::Free, [0.; 3]);
                let weights = body.envelope_weights(&frame);
                let actual = normals(&body.skin_frame(&frame).unwrap(), body.triangles());
                let mut checked = 0;
                for (i, row) in body.skin().iter().enumerate() {
                    let [x, _, z] = body.basis.points[i];
                    let mut n = rest[i];
                    for k in active {
                        n = add(n, mul(fields[k][i], weights[k]));
                    }
                    if usize::from(x < 0.) != side {
                        assert_eq!(n, rest[i]);
                        continue;
                    }
                    if body.basis.regions[i] != Region::Leg || !(0.34..0.68).contains(&z) {
                        continue;
                    }
                    let mut world = [0.; 3];
                    for (j, w) in row.joints.into_iter().zip(row.weights) {
                        world = add(world, mul(rot(frame.world[usize::from(j)], n), w));
                    }
                    assert!(
                        dist(unit(world), actual[i]) < 1e-8,
                        "joint {joint}, angle {angle}, point {i}"
                    );
                    checked += 1;
                }
                assert!(checked > 1000);
            }
        }
    }
}
