//! Pose-space displacements for thigh and calf compression. The fields are
//! evaluated in material coordinates before the joint palette is applied.
//! These artistic correctives limit volume loss, without enforcing constant
//! volume or modelling a tissue constitutive law.
use crate::{
    Body, Frame, Point,
    basis::Region,
    math::{add, mul},
    shape::{bump, smooth},
};
use std::borrow::Cow;

mod knee;
pub(crate) use knee::Knees;

pub(crate) const NAMES: [&str; 8] = [
    "Hip.L", "Knee.L", "Hip.R", "Knee.R", "Fold.L", "Fold.R", "Deep.L", "Deep.R",
];
pub(crate) type Channels = [f64; NAMES.len()];

pub(crate) struct Flexion {
    // Compact, sorted and shared by every fit. Millimetres on the 1800 mm form.
    pub(crate) targets: [Vec<(u32, Point)>; 4],
}

impl Flexion {
    pub(crate) fn new(points: &[Point], regions: &[Region]) -> Self {
        let mut targets: [Vec<_>; 4] = std::array::from_fn(|_| Vec::new());
        for (i, (&p, &region)) in points.iter().zip(regions).enumerate() {
            if !matches!(region, Region::Leg | Region::Body) {
                continue;
            }
            let [x, y, z] = p.map(|t| t * 1000.);
            if !(182.0..1220.).contains(&z) {
                continue;
            }
            let r = x.abs();
            let lateral = smooth(r, 71., 156.);
            let rear = smooth(y, 0., 92.);
            let front = smooth(y, 12., -64.);
            let seat = bump(z, 863., 145.);
            let waist = bump(z, 982., 137.);
            let thigh = bump(z, 715., 174.);
            // Move the compressed anterior hip outward and back over
            // the seat. Feather posterior support across the midline.
            let hip = mul(
                [
                    x.signum() * lateral * (17. * thigh + 22. * waist + 6. * seat),
                    rear * (20. * seat + 14. * thigh + 7. * waist)
                        * (0.42 + 0.58 * smooth(r, 3., 92.))
                        - 9. * front * bump(z, 670., 130.),
                    1.8 * seat * rear,
                ],
                smooth(z, 506., 758.) * smooth(z, 1220., 924.),
            );
            let left = smooth(x, -50., 50.);
            if hip != [0.; 3] {
                for (k, f) in [(0, left), (2, 1. - left)] {
                    if f > 0. {
                        targets[k].push((i as u32, mul(hip, f)));
                    }
                }
            }
            if region == Region::Leg && z < 805. {
                // Avoid filling the popliteal crease or moving a planted foot.
                let medial = smooth(r, 101., 30.) * smooth(r, 9., 39.);
                let condyle = bump(z, 525., 193.);
                let knee = mul(
                    [
                        x.signum() * (13. * lateral - 6. * medial) * condyle,
                        -10. * front * condyle + 5. * rear * bump(z, 307., 79.),
                        0.,
                    ],
                    1.54 * smooth(z, 182., 405.) * smooth(z, 805., 646.),
                );
                if knee != [0.; 3] {
                    targets[if x > 0. { 1 } else { 3 }].push((i as u32, knee));
                }
            }
        }
        Self { targets }
    }
}

impl Body {
    pub(crate) fn flexion_scale_m(&self) -> f64 {
        self.shape.transverse * self.person.height_m / 1800.
    }

    pub(crate) fn flexion_weights(&self, frame: &Frame) -> [f64; 4] {
        let mut weights = [0.; 4];
        for (offset, upper) in [(0, 2), (2, 22)] {
            // Use the signed flexion component of the local half-angle.
            // Multiplying by the scalar sign makes q and -q equivalent.
            let q = frame.local[upper];
            let flex = (-q.x * q.w.signum()).max(0.);
            let h = flex * (1.16 * flex + 0.046 + self.shape.stocky * (0.49 * flex + 0.104));
            let k = frame.local[upper + 2];
            weights[offset] = self.shape.adult * h.min(1.);
            weights[offset + 1] = self.shape.adult * (k.x * k.w.signum()).max(0.);
        }
        weights
    }

    pub(crate) fn flexed_bind(&self, weights: [f64; 4]) -> Cow<'_, [Point]> {
        if weights == [0.; 4] {
            return Cow::Borrowed(&self.vertices);
        }
        let mut points = self.vertices.clone();
        for (target, weight) in self.basis.flexion.targets.iter().zip(weights) {
            if weight == 0. {
                continue;
            }
            let scale = weight * self.flexion_scale_m();
            for &(i, delta) in target {
                let p = &mut points[i as usize];
                *p = add(*p, mul(delta, scale));
            }
        }
        Cow::Owned(points)
    }

    /// Keep the adult volume model separate from the surface that follows
    /// the hinge at every age. Share the first knee driver between them.
    pub(crate) fn envelope_weights(&self, frame: &Frame) -> Channels {
        let mut output = [0.; NAMES.len()];
        output[..4].copy_from_slice(&self.flexion_weights(frame));
        for (side, joint) in [4, 24].into_iter().enumerate() {
            let q = frame.local[joint];
            let [bend, fold, deep] = knee::weights((q.x * q.w.signum()).max(0.));
            output[1 + 2 * side] = bend;
            output[4 + side] = fold;
            output[6 + side] = deep;
        }
        output
    }

    pub(crate) fn envelope_bind(&self, weights: Channels) -> Cow<'_, [Point]> {
        let [hl, kl, hr, kr, fl, fr, dl, dr] = weights;
        let adult = self.shape.adult;
        let mut out = self.flexed_bind([hl, adult * kl, hr, adult * kr]);
        for (side, w) in [[kl, fl, dl], [kr, fr, dr]].into_iter().enumerate() {
            if w != [0.; 3] {
                let knees = self.knees.get_or_init(|| Knees::fit(self));
                knees.apply(out.to_mut(), side, w);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        EXAMPLE_ADULT, EXAMPLE_CHILD, Legs, Pose,
        math::{Q, volume},
        parse,
    };

    #[test]
    fn channels_are_local_and_respect_age_and_quaternion_sign() {
        let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let bind = b.bind_frame();
        assert!(matches!(
            b.flexed_bind(b.flexion_weights(&bind)),
            Cow::Borrowed(_)
        ));
        let mut p = Pose::default();
        p.set("left.knee", 116.).unwrap();
        let mut f = b.pose(&p).unwrap();
        let weights = b.flexion_weights(&f);
        assert_eq!([weights[0], weights[2], weights[3]], [0.; 3]);
        assert!((weights[1] - 58_f64.to_radians().sin()).abs() < 1e-12);
        let q = f.local[4];
        f.local[4] = Q::new(-q.x, -q.y, -q.z, -q.w);
        assert_eq!(b.flexion_weights(&f), weights);
        let points = b.flexed_bind(weights);
        let mut moved = 0;
        for (&v, &bent) in b.vertices.iter().zip(points.iter()) {
            if bent != v {
                moved += 1;
                assert!(v[0] > 0. && v[2] > 0.1 && v[2] < 0.92);
            }
        }
        assert!(moved > 0);
        let child = Body::fit(&parse(EXAMPLE_CHILD).unwrap()).unwrap();
        assert_eq!(child.flexion_weights(&child.pose(&p).unwrap()), [0.; 4]);
    }

    #[test]
    fn flexion_reduces_squat_volume_loss_for_a_heavy_fit() {
        let mut request = parse(EXAMPLE_ADULT).unwrap();
        request.height_m = Some(1.60);
        request.age_years = 36.;
        request.legs = Legs::Average;
        request.mass_kg = 100.;
        request.body_fat_percent = Some(38.);
        let body = Body::fit(&request).unwrap();
        let frame = body.pose(&Pose::preset("squat").unwrap()).unwrap();
        let mut linear = frame.clone();
        // Keep all world transforms and weights, disable only the corrective drivers.
        linear.local.fill(Q::identity());
        let loss = |f: &Frame| {
            let v = body.skin_frame(f).unwrap();
            (volume(&v, body.triangles()) / body.report().volume_m3 - 1.).abs()
        };
        assert!(loss(&frame) < loss(&linear) * 0.5);
    }
}
