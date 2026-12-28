//! The thin semilunar fold at the nasal end of each eye. Its insertion stays
//! under the lid. Let the exposed wing ride over the cornea in adduction.
use super::{mesh::seat, pack::Part};
use crate::{
    Body, Point, Result, Sample, Side,
    expression::eye_front,
    face::{CORNEAL_RISE, EYE_CENTRE, GLOBE_RADIUS},
    math::{Q, rot},
    shape::smooth,
};

#[derive(Clone)]
pub(super) struct Lift {
    pub side: Side,
    pub weights: Vec<f64>,
}

/// The component pointing towards the nose, measured in the head. A turn
/// of the whole head must leave the fold at rest.
fn inward(turn: Q, side: Side) -> f64 {
    -side.sign() * rot(turn, [0., -1., 0.])[0]
}

/// Keep a common clock for all morphs. Rotation interpolates on a sphere
/// whereas glTF interpolates the support weights linearly. During a fast
/// saccade the cornea can therefore catch up with the fold between keys.
/// Sample that arc and give the two end poses a share of the slack needed.
fn track(turns: &[Q], side: Side) -> Vec<f64> {
    let rest: Vec<_> = turns
        .iter()
        .map(|&q| smooth(inward(q, side), 0.19, 0.70))
        .collect();
    let mut weights = rest.clone();
    for (i, pair) in turns.windows(2).enumerate() {
        let (a, b) = (rest[i], rest[i + 1]);
        if a == 1. && b == 1. {
            continue;
        }
        let mut extra: f64 = 0.;
        for j in 1..16 {
            let t = f64::from(j) / 16.;
            let mut q = pair[0];
            q.slerp(&pair[1], t);
            let support = 0.96 * smooth(inward(q, side), 0.215, 0.735);
            let at = a + t * (b - a);
            if support > at {
                extra = extra.max((support - at) / (1. - at));
            }
        }
        weights[i] = weights[i].max(a + extra * (1. - a));
        weights[i + 1] = weights[i + 1].max(b + extra * (1. - b));
    }
    weights
}

pub(super) fn lift(body: &Body, part: &Part, samples: &[Sample]) -> Result<Option<Lift>> {
    let side = match part.sections[0].name.as_str() {
        "corner_L" => Side::Left,
        "corner_R" => Side::Right,
        _ => return Ok(None),
    };
    let eye = body.index(&format!("eye.{}", side.suffix()))?;
    let turns: Vec<_> = samples.iter().map(|s| s.frame.local[eye]).collect();
    let weights = track(&turns, side);
    Ok(weights
        .iter()
        .any(|&x| x > 0.)
        .then_some(Lift { side, weights }))
}

/// In the Sculta recipe the medial insertion already turns over the
/// sphere swept by the corneal pole. Move the free part through the
/// remaining depth difference. The two walls at one (x,z) move together.
fn raised([x, y, z]: Point) -> Point {
    let u = x.abs() - EYE_CENTRE[0];
    let v = z - EYE_CENTRE[2];
    let radius = GLOBE_RADIUS + CORNEAL_RISE;
    let pole = EYE_CENTRE[1] - (radius * radius - u * u - v * v).max(0.).sqrt();
    let lift = (eye_front([x.abs(), z]) - pole).max(0.) * smooth(u, -11.5, -9.69);
    [x, y - lift, z]
}

pub(super) fn over_dome(body: &Body, part: &Part) -> Vec<Point> {
    part.rest_mm
        .iter()
        .map(|&p| seat(body, raised(p)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{axis, compose, dot, length, mix, sub};
    use crate::portrait::pack;

    fn gaze(side: Side, yaw: f64, pitch: f64) -> Q {
        compose(
            axis([0., 0., 1.], -side.sign() * yaw),
            axis([1., 0., 0.], -pitch),
        )
    }

    /// Signed radial comparison in the rotating globe frame. Use the
    /// spherical surface on the back and outside the corneal footprint.
    fn gap(p: Point, forward: Point) -> f64 {
        let axial = dot(p, forward);
        let r = length(p);
        let transverse = (r * r - axial * axial).max(0.).sqrt();
        if axial <= 0. || transverse >= 6.02 {
            return r - GLOBE_RADIUS;
        }
        let z = (GLOBE_RADIUS.powi(2) - transverse.powi(2)).sqrt()
            + CORNEAL_RISE * (1. - (transverse / 6.02).powi(2)) * smooth(transverse, 6.02, 5.32);
        r - z.hypot(transverse)
    }

    #[test]
    fn the_insertions_stay_put_and_only_an_inward_look_lifts_the_fold() {
        for side in [Side::Left, Side::Right] {
            let outward =
                [(-31., 0.), (0., 25.), (0., -25.), (0., 0.)].map(|(y, p)| gaze(side, y, p));
            assert_eq!(track(&outward, side), vec![0.; outward.len()]);
            let nasal = [0., 12., 25., 37., 53.].map(|y| gaze(side, y, 0.));
            let w = track(&nasal, side);
            assert_eq!(w[0], 0.);
            assert!(w.windows(2).all(|p| p[0] < p[1]));
            assert_eq!(w[4], 1.);
            let root = [side.sign() * (EYE_CENTRE[0] - 11.6), -75., 1686.];
            assert_eq!(root, raised(root));
        }
    }

    #[test]
    fn packed_folds_clear_the_dome_between_even_widely_spaced_keys() {
        for side in [Side::Left, Side::Right] {
            let name = format!("corner_{}", side.suffix());
            let part = pack::parts()
                .unwrap()
                .iter()
                .find(|p| p.sections[0].name == name)
                .unwrap();
            let mut centre = EYE_CENTRE;
            centre[0] *= side.sign();
            let points: Vec<_> = part
                .rest_mm
                .iter()
                .map(|&p| {
                    let high = raised(p);
                    assert!(high[1] <= p[1] && high[0] == p[0] && high[2] == p[2]);
                    (sub(p, centre), sub(high, centre))
                })
                .collect();
            let forward = |q| rot(q, [0., -1., 0.]);
            // This would collide without the corrective.
            let turned = forward(gaze(side, 53., 0.));
            assert!(points.iter().any(|&(p, _)| gap(p, turned) < 0.));
            for ((y0, p0), (y1, p1)) in [
                ((0., 0.), (53., 0.)),
                ((-31., 0.), (53., 0.)),
                ((28., 25.), (53., -25.)),
                ((53., -8.), (-31., 0.)),
                ((0., -25.), (28., 0.)),
                ((28., 0.), (53., -8.)),
            ] {
                let q = [gaze(side, y0, p0), gaze(side, y1, p1)];
                let w = track(&q, side);
                for j in 0..=64 {
                    let t = f64::from(j) / 64.;
                    let a = w[0] + (w[1] - w[0]) * t;
                    assert!((0.0..=1.0).contains(&a));
                    let mut eye = q[0];
                    eye.slerp(&q[1], t);
                    let ray = forward(eye);
                    for &(rest, lifted) in &points {
                        let distance = gap(mix(rest, lifted, a), ray);
                        assert!(distance > 0., "{name} {y0}..{y1} at {t} gap {distance}");
                    }
                }
            }
        }
    }
}
