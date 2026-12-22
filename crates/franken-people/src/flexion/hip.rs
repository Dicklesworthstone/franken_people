//! A fold between the lower abdomen and the front of the thigh.
//! The hip can flex farther than the shank swings when the pelvis tilts.
//! Measure the bend relative to the pelvis so translations, walking speed
//! and the orientation of the whole figure cannot engage the fold.
use super::Pair;
use crate::{
    Body, JOINTS, Support,
    basis::Region,
    math::{Q, add, axis, mul, rot, sub},
    rig::TRUNK,
    shape::{bump, smooth},
};

const BEND_DEG: f64 = 120.;
const X: [f64; 3] = [1., 0., 0.];

pub(super) fn weight(q: Q) -> f64 {
    let s = (-q.x * q.w.signum()).clamp(0., 1.);
    let degrees = 2. * s.asin().to_degrees();
    // The front of the pelvic ring needs coverage before the thigh
    // reaches horizontal. Start and finish with zero velocity.
    smooth(degrees, 48., BEND_DEG)
}

pub(super) fn fit(body: &Body) -> Pair {
    // Construct a sagittal reference bend with the lower back inclined.
    // No ground, time, joint targets or inverse kinematics enter this fit.
    let mut local = vec![Q::identity(); JOINTS];
    for i in [2, 22] {
        local[i] = axis(X, -BEND_DEG);
    }
    for (i, share) in TRUNK {
        local[i] = axis(X, 26. * share);
    }
    let frame = body.forward(local, Support::Free, [0.; 3]);
    let bind = body.flexed_bind(body.flexion_weights(&frame));
    let bisect = axis(X, BEND_DEG * 0.5);
    let scale = body.person.height_m / 1800.;
    let transverse = body.shape.transverse;
    let young = 1. - body.shape.adult;
    let mut pair = Pair::default();
    for (i, row) in body.skin().iter().enumerate() {
        if !matches!(body.basis.regions[i], Region::Body | Region::Leg) {
            continue;
        }
        let [x, y, z] = body.basis.points[i].map(|v| v * 1000.);
        let d = z - 940.;
        let cover = smooth(y, 3., -38.) * smooth(d.abs(), 436., 348.);
        let band = smooth(z, 650., 782.) * smooth(z, 1270., 1130.);
        if cover == 0. && band == 0. {
            continue;
        }
        // In the plane halfway between the pelvis and thigh, measure
        // both the skinned point and the direction of its local Y axis.
        let mut point = [0.; 3];
        let mut direction = [0.; 3];
        for (&j, w) in row
            .joints
            .iter()
            .zip(row.weights)
            .take_while(|(_, w)| *w > 0.)
        {
            let j = j as usize;
            point = add(point, mul(frame.transform(body, j, bind[i]), w));
            direction = add(direction, mul(rot(frame.world[j], [0., 1., 0.]), w));
        }
        let pivot = frame.heads[if x < 0. { 22 } else { 2 }];
        let [_, radial, axial] = mul(rot(bisect, sub(point, pivot)), 1. / scale);
        let [_, c, s] = rot(bisect, direction);
        // The fold curves toward the thigh under the abdomen. Bleed
        // each bank into a common line through the middle of the fold.
        // Dimensions here are mm on the 1800 mm construction.
        let side = smooth(x.abs(), 192., 131.);
        let middle = 6. * bump(d, 0., 180.) * (0.3 + 0.7 * smooth(x.abs(), 35., 86.)) * side
            + 0.205 * (radial + 85.).min(0.);
        let need = 11. * (d.abs() / 75.).tanh() - d.signum() * (axial - middle);
        let slide = 0.5 * (need + need.hypot(3.)) * d.signum() * smooth(d.abs(), 0., 35.)
            + bump(d, 0., 35.) * (middle - axial);
        let mut lift = cover * slide;
        let mut depth = cover * (-13. * bump(d, 0., 145.) * side + 0.2 * lift.max(0.));
        // Carry both banks of the fold around the front of the pelvis.
        // Moving them only toward the thigh covers the iliac spine but
        // uncovers the femoral neck. Fill the anterior hollow radially
        // in the bisecting frame, fading into the central crease.
        let r = x.abs();
        let flank = smooth(y, 66., -36.)
            * bump(r, 111., 101.)
            * bump(d, 10., 269.)
            * (0.3 + 0.7 * smooth(r, 19., 85.));
        // Keep the saddle below the pubic join and preserve thickness
        // behind each sitting bone as the thigh rotates forward.
        let saddle = bump(r, 0., 72.) * bump(y, 21., 99.) * bump(z, 840., 140.);
        let seat = smooth(y, 21., 88.) * bump(r, 53., 51.) * bump(z, 843., 126.);
        lift -= band * ((5. * transverse - 4. * young) * flank + 25. * transverse * saddle);
        // On fuller bodies the abdomen already extends past the pelvic
        // rim. Giving it the full extra depth buckles the waist halfway
        // through the descent, even if the final pose looks clear.
        let support = 83. - 34. * body.shape.stocky * smooth(z, 790., 985.);
        depth -= band * transverse * (support * flank + 13. * saddle);
        depth += band * (4.5 + 13.5 * young) * seat;
        // Allow the front of the thigh to travel up into the crease.
        // The outside of each quadriceps has to follow the femur as
        // well, even when the trunk has very little forward lean.
        let quadriceps = smooth(y, -31., -74.) * smooth(z, 570., 682.) * bump(r, 78., 90.);
        // A fuller lower abdomen needs to travel with the thigh during
        // the transition to full flexion, above the main thigh correction.
        let abdomen = 5. * body.shape.stocky * bump(z, 1005., 78.);
        lift += quadriceps * ((10. + 13. * body.shape.stocky) * smooth(z, 976., 830.) + abdomen);
        // Keep depth at the proximal end of the shorter, younger thigh.
        depth -= 2.5 * young * quadriceps * bump(z, 882., 60.);
        // Each local rotation is about X. Its weighted 2 by 2 block is
        // [c, -s; s, c]. The reference arcs span less than a half turn.
        let delta = mul(
            [0., c * depth + s * lift, c * lift - s * depth],
            scale / (c * c + s * s),
        );
        let left = smooth(x, -80., 80.);
        for (rows, share) in pair.0.iter_mut().zip([left, 1. - left]) {
            if share > 0. {
                rows.push((i as u32, mul(delta, share)));
            }
        }
    }
    pair
}
