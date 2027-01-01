//! Pose-space displacements for the hips, knees, shoulders, elbows and fingers. The fields are
//! evaluated in material coordinates before the joint palette is applied.
//! These artistic correctives limit volume loss, without enforcing constant
//! volume or modelling a tissue constitutive law.
use crate::{
    Body, Frame, Point,
    basis::Region,
    math::{add, mul},
    shape::{bump, smooth},
};
use std::{borrow::Cow, sync::OnceLock};

mod breath;
mod elbow;
mod flank;
mod hip;
mod knee;
mod knuckle;
mod shoulder;
pub(crate) use elbow::contact::{CEILING_DEG as ELBOW_MAX_DEG, measure as measure_elbow};
pub use elbow::contact::{ElbowLimit, ElbowSection};
pub(crate) use elbow::{TURN, reference as elbow_reference, rolled};
pub(crate) use flank::reference as flank_reference;
use knee::Knees;
pub(crate) use knee::{knots as knee_knots, weights as knee_weights};
pub(crate) use shoulder::reference as reach_reference;

pub(crate) const NAMES: [&str; BREATH[1] + 1] = [
    "Hip.L",
    "Knee.L",
    "Hip.R",
    "Knee.R",
    "Fold.L",
    "Fold.R",
    "Deep.L",
    "Deep.R",
    "Groin.L",
    "Groin.R",
    "Reach.L",
    "Reach.R",
    "Lift.L",
    "Lift.R",
    "High.L",
    "High.R",
    "Flank.L",
    "Flank.R",
    "Collar.L",
    "Collar.R",
    "Shrug.L",
    "Shrug.R",
    "Overhead.L",
    "Overhead.R",
    "Rise.L",
    "Rise.R",
    "Elbow.L",
    "Elbow.R",
    "Crook.L",
    "Crook.R",
    "Close.L",
    "Close.R",
    "Clasp.L",
    "Clasp.R",
    "StraightRollNeg.L",
    "StraightRollNeg.R",
    "StraightRollPos.L",
    "StraightRollPos.R",
    "StraightRollArc.L",
    "StraightRollArc.R",
    "ElbowRollNeg.L",
    "ElbowRollNeg.R",
    "ElbowRollPos.L",
    "ElbowRollPos.R",
    "ElbowRollArc.L",
    "ElbowRollArc.R",
    "CloseRollNeg.L",
    "CloseRollNeg.R",
    "CloseRollPos.L",
    "CloseRollPos.R",
    "CloseRollArc.L",
    "CloseRollArc.R",
    "ClaspRollNeg.L",
    "ClaspRollNeg.R",
    "ClaspRollPos.L",
    "ClaspRollPos.R",
    "ClaspRollArc.L",
    "ClaspRollArc.R",
    "Knuckles.L",
    "Knuckles.R",
    "Ribs",
    "Belly",
];
/// Channels whose weight is a volume of air in litres.
pub(crate) const BREATH: [usize; 2] = [KNUCKLE[1] + 1, KNUCKLE[1] + 2];
pub(crate) const KNUCKLE: [usize; 2] = [ROLL + 2 * elbow::CHANNELS, ROLL + 2 * elbow::CHANNELS + 1];
pub(crate) type Channels = [f64; NAMES.len()];
/// The first shoulder channel. Two follow for each elevation, then those of an arm at the flank
/// and two per clavicle elevation and per elbow bend.
pub(crate) const REACH: usize = 10;
pub(crate) const FLANK: usize = REACH + 2 * shoulder::REACH.len();
pub(crate) const COLLAR: usize = FLANK + 2;
pub(crate) const ELBOW: usize = COLLAR + 2 * shoulder::REACH.len();
/// Each roll station carries both directions and an arc correction, left then right.
pub(crate) const ROLL: usize = ELBOW + 2 * elbow::BEND.len();

/// Bind-space fields for this fit. A stationary model pays for none of them.
#[derive(Default)]
pub(crate) struct Bends {
    knees: OnceLock<Knees>,
    knuckles: OnceLock<Pair>,
    hips: OnceLock<Pair>,
    shoulders: [OnceLock<Pair>; shoulder::REACH.len()],
    flanks: OnceLock<Pair>,
    collars: [OnceLock<Pair>; shoulder::REACH.len()],
    elbows: [OnceLock<Pair>; elbow::BEND.len()],
    rolls: [OnceLock<Pair>; elbow::TURNS],
    breath: OnceLock<Pair>,
}

#[derive(Default)]
struct Pair([Vec<(u32, Point)>; 2]);

impl Pair {
    fn apply(&self, points: &mut [Point], side: usize, weight: f64) {
        for &(i, delta) in &self.0[side] {
            let p = &mut points[i as usize];
            *p = add(*p, mul(delta, weight));
        }
    }
}

/// The knee's share of the adult volume model at full weight, in millimetres on the 1800 mm form,
/// at a point given in the same units. The condyles broaden and the front comes forward. Avoid
/// filling the popliteal crease or moving a planted foot.
fn knee_push([x, y, z]: Point) -> Point {
    let r = x.abs();
    let lateral = smooth(r, 71., 156.);
    let rear = smooth(y, 0., 92.);
    let front = smooth(y, 12., -64.);
    let medial = smooth(r, 101., 30.) * smooth(r, 9., 39.);
    let condyle = bump(z, 525., 193.);
    mul(
        [
            x.signum() * (13. * lateral - 6. * medial) * condyle,
            -10. * front * condyle + 5. * rear * bump(z, 307., 79.),
            0.,
        ],
        1.54 * smooth(z, 182., 405.) * smooth(z, 805., 646.),
    )
}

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
                let knee = knee_push([x, y, z]);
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
            output[KNUCKLE[side]] =
                knuckle::weight(frame, [crate::Side::Left, crate::Side::Right][side]);
            let q = frame.local[joint];
            let [bend, fold, deep] = knee::weights((q.x * q.w.signum()).max(0.));
            output[1 + 2 * side] = bend;
            output[4 + side] = fold;
            output[6 + side] = deep;
            output[8 + side] = hip::weight(frame.local[joint - 2]);
            let reach = shoulder::weights(self, frame, 50 + side * 26);
            for (k, weight) in reach.into_iter().enumerate() {
                output[REACH + 2 * k + side] = weight;
            }
            output[FLANK + side] = flank::weight(self, frame, 50 + side * 26);
            let collar =
                shoulder::collar_weights(frame, [crate::Side::Left, crate::Side::Right][side]);
            for (k, weight) in collar.into_iter().enumerate() {
                output[COLLAR + 2 * k + side] = weight;
            }
            let bend = elbow::weights(self, frame, 50 + side * 26);
            for (k, weight) in bend.into_iter().enumerate() {
                output[ELBOW + 2 * k + side] = weight;
            }
            for (k, weight) in elbow::rolls(self, frame, 50 + side * 26)
                .into_iter()
                .enumerate()
            {
                output[ROLL + 2 * k + side] = weight;
            }
        }
        for (channel, litres) in BREATH.into_iter().zip(breath::weights(frame.breath_l)) {
            output[channel] = litres;
        }
        output
    }

    /// How far one litre of air shifts both drawn `ends` of the breastbone in the bind posture, in metres.
    pub(crate) fn breastbone_rise(&self, ends: [Point; 2]) -> [Point; 2] {
        let breath = self.bends.breath.get_or_init(|| breath::fit(self));
        breath::breastbone(self, breath, ends)
    }

    pub(crate) fn envelope_bind(&self, weights: Channels) -> Cow<'_, [Point]> {
        let [hl, kl, hr, kr, fl, fr, dl, dr, gl, gr, ..] = weights;
        let adult = self.shape.adult;
        let mut out = self.flexed_bind([hl, adult * kl, hr, adult * kr]);
        for (side, w) in [[kl, fl, dl], [kr, fr, dr]].into_iter().enumerate() {
            if w != [0.; 3] {
                let knees = self.bends.knees.get_or_init(|| Knees::fit(self));
                knees.apply(out.to_mut(), side, w);
            }
            let closing = weights[KNUCKLE[side]];
            if closing != 0. {
                let field = self.bends.knuckles.get_or_init(|| knuckle::fit(self));
                field.apply(out.to_mut(), side, closing);
            }
            let groin = [gl, gr][side];
            if groin != 0. {
                let hips = self.bends.hips.get_or_init(|| hip::fit(self));
                hips.apply(out.to_mut(), side, groin);
            }
            for (key, cache) in self.bends.shoulders.iter().enumerate() {
                let reach = weights[REACH + 2 * key + side];
                if reach != 0. {
                    let shoulders = cache.get_or_init(|| shoulder::fit(self, key));
                    shoulders.apply(out.to_mut(), side, reach);
                }
            }
            for (key, cache) in self.bends.collars.iter().enumerate() {
                let rise = weights[COLLAR + 2 * key + side];
                if rise != 0. {
                    let collars = cache.get_or_init(|| shoulder::fit_collar(self, key));
                    collars.apply(out.to_mut(), side, rise);
                }
            }
            let hang = weights[FLANK + side];
            if hang != 0. {
                let flanks = self.bends.flanks.get_or_init(|| flank::fit(self));
                flanks.apply(out.to_mut(), side, hang);
            }
            for (key, cache) in self.bends.elbows.iter().enumerate() {
                let bend = weights[ELBOW + 2 * key + side];
                if bend != 0. {
                    let elbows = cache.get_or_init(|| elbow::fit(self, key));
                    elbows.apply(out.to_mut(), side, bend);
                }
            }
            for (k, cache) in self.bends.rolls.iter().enumerate() {
                // Subtract the mean of the two turns for the arc correction.
                // Only the export needs a separate field for that mean.
                let start = ROLL + 6 * (k / 2) + side;
                let weight = weights[start + 2 * (k % 2)] - 0.5 * weights[start + 4];
                if weight != 0. {
                    let roll = cache.get_or_init(|| {
                        let neutral = elbow::ROLL[k / 2].map(|key| {
                            self.bends.elbows[key].get_or_init(|| elbow::fit(self, key))
                        });
                        elbow::unroll(self, k, neutral)
                    });
                    roll.apply(out.to_mut(), side, weight);
                }
            }
        }
        for (part, channel) in BREATH.into_iter().enumerate() {
            if weights[channel] != 0. {
                let breath = self.bends.breath.get_or_init(|| breath::fit(self));
                breath.apply(out.to_mut(), part, weights[channel]);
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
        math::{Q, dist, volume},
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
    fn elbow_and_breath_share_a_pose_without_sharing_channels() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let weights = |p: &Pose| body.envelope_weights(&body.pose(p).unwrap());
        let mut p = Pose::preset("stand").unwrap();
        // A relaxed arm bends enough to drive its own fields.
        p.set("left.elbow", 0.).unwrap();
        p.set("right.elbow", 105.).unwrap();
        let bent = weights(&p);
        assert!(bent[ELBOW..ROLL].iter().any(|&w| w > 0.));
        assert_eq!(bent[BREATH[0]..], [0., 0.]);
        p.breath_l = 0.5;
        let both = weights(&p);
        assert_eq!(both[..BREATH[0]], bent[..BREATH[0]]);
        assert_eq!(both[BREATH[0]..], breath::weights(p.breath_l));
        assert!(both[BREATH[0]..].iter().all(|&w| w > 0.));
        p.set("right.elbow", 0.).unwrap();
        let air = weights(&p);
        assert_eq!(both[BREATH[0]..], air[BREATH[0]..]);
        assert!(air[ELBOW..BREATH[0]].iter().all(|&w| w == 0.));
    }

    #[test]
    fn a_rising_clavicle_carries_its_own_side_of_the_chest() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        for (offset, side) in [crate::Side::Left, crate::Side::Right]
            .into_iter()
            .enumerate()
        {
            let mut frame = body.bind_frame();
            let pivot = side.arm() - 2;
            for key in 0..shoulder::REACH.len() {
                let (back, upper) = reach_reference(&body, side, key);
                frame.local[pivot] = crate::rig::inverse(back);
                frame.local[side.arm()] = Q::identity();
                let raised = body.envelope_weights(&frame);
                let channel = COLLAR + 2 * key + offset;
                assert_eq!(raised[channel], 1.);
                assert!(raised[REACH..FLANK].iter().all(|&w| w == 0.));
                let mut test = [0.; NAMES.len()];
                test[channel] = 1.;
                let inner = body.envelope_bind(test);
                let mut chest = 0;
                for (i, p) in inner.iter().enumerate() {
                    if *p != body.vertices[i] {
                        let [x, _, z] = body.basis.points[i];
                        assert!(
                            x * side.sign() > 0. && x.abs() < 0.082 && (1.28..1.558).contains(&z)
                        );
                        chest += usize::from(x.abs() < 0.05);
                    }
                }
                assert!(chest > 0);
                frame.local[side.arm()] = upper;
                let reaching = body.envelope_weights(&frame);
                assert_eq!(raised[COLLAR..ELBOW], reaching[COLLAR..ELBOW]);
                assert!(reaching[REACH + 2 * key + offset] > 0.99);
            }
        }
    }

    #[test]
    fn high_flexion_follows_each_limb_in_its_parent_frame() {
        for desc in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let mut p = Pose::preset("stand").unwrap();
            let channels = |pose: &Pose| b.envelope_weights(&b.pose(pose).unwrap());
            // Relaxed arms drive the fields of the elbows and no other.
            assert_eq!(channels(&p)[8..ELBOW], [0.; ELBOW - 8]);
            p.edit("left.elbow=0").unwrap();
            p.edit("right.elbow=0").unwrap();
            assert_eq!(channels(&p)[8..], [0.; NAMES.len() - 8]);
            p.edit("left.hip=111").unwrap();
            p.edit("right.shoulder=118").unwrap();
            let frame = b.pose(&p).unwrap();
            let w = b.envelope_weights(&frame);
            assert!(w[8] > 0. && w[11] > 0.);
            assert_eq!([w[9], w[10], w[12], w[14]], [0.; 4]);
            let mut opposite = frame.clone();
            for joint in [2, 74, 76] {
                let q = opposite.local[joint];
                opposite.local[joint] = Q::new(-q.x, -q.y, -q.z, -q.w);
            }
            assert_eq!(w, b.envelope_weights(&opposite));
            for edit in [
                "pelvis=16",
                "spine=26",
                "right.arm_twist=40",
                "right.elbow=65",
            ] {
                p.edit(edit).unwrap();
                // A bent elbow drives its own fields and no other.
                for (a, b) in channels(&p)[..ELBOW].iter().zip(w) {
                    assert!((a - b).abs() < 1e-12, "{desc} {edit}");
                }
            }
            for (index, region, sign) in [
                (8, Region::Leg, 1.),
                (11, Region::Arm, -1.),
                (13, Region::Arm, -1.),
                (15, Region::Arm, -1.),
            ] {
                let mut isolated = [0.; NAMES.len()];
                isolated[index] = 1.;
                let mut limb = 0;
                let mut torso = 0;
                for (i, &v) in b.envelope_bind(isolated).iter().enumerate() {
                    assert!(v.into_iter().all(f64::is_finite));
                    if v != b.vertices[i] {
                        let x = b.basis.points[i][0] * sign;
                        assert!(x > if index == 8 { -0.081 } else { 0. });
                        if b.basis.regions[i] == region {
                            limb += 1;
                        } else {
                            assert_eq!(b.basis.regions[i], Region::Body);
                            if index != 8 {
                                let z = b.basis.points[i][2];
                                assert!(x > 0.05 && z > 1.2, "{desc} {index} {x} {z}");
                            }
                            torso += 1;
                        }
                    }
                }
                assert!(limb > 0 && torso > 0);
            }
            // A bent elbow moves skin of its own arm and nothing else.
            for index in (ELBOW + 1..ROLL).step_by(2) {
                let mut isolated = [0.; NAMES.len()];
                isolated[index] = 1.;
                let bent = b.envelope_bind(isolated);
                let moved: Vec<_> = (0..bent.len())
                    .filter(|&i| bent[i] != b.vertices[i])
                    .collect();
                assert!(moved.len() > 1000, "{desc} {index}");
                let [shoulder, hinge] = [76, 78].map(|j| b.joints[j].head_m);
                let reach = 0.26 / 0.3196 * dist(shoulder, hinge);
                assert!(moved.iter().all(|&i| {
                    b.basis.regions[i] == Region::Arm
                        && b.basis.points[i][0] < 0.
                        && dist(b.vertices[i], hinge) < reach
                }));
            }
        }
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
