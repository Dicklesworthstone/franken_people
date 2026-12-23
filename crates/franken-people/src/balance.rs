//! Keep the weight of a figure over two planted feet. The ankles, the hips and the tilt of
//! the pelvis share the correction, so the feet stay flat and the knees keep their angle.
use crate::{Body, CONTACT_BAND_M, Frame, Point, Pose, Result, Segment, math::*};

/// Share of half the length of the feet that the centre of mass may use. What remains is
/// left for the push that starting and stopping need.
const ROOM: f64 = 0.55;
/// Angles that a correction approaches and never reaches.
const ANKLE_DEG: f64 = 29.5;
const PELVIS_DEG: f64 = 34.;
const HIP_DEG: f64 = 119.;
const SPINE_DEG: f64 = 58.;
/// Extension, which the neck counts as negative.
const NECK_DEG: f64 = 48.;

/// The smaller of two angles, with the corner rounded over a few degrees. A limit that cut
/// in at once would jerk the whole trunk.
fn softer(a: f64, b: f64) -> f64 {
    0.5 * (a + b - (a - b).hypot(6.))
}

/// What the centre of mass needs from a body that stands.
pub(crate) struct Stance {
    segments: Vec<Segment>,
    /// Middle and half length of the soles along Y, in metres.
    middle: f64,
    half: f64,
}

impl Stance {
    pub(crate) fn weight(&self, body: &Body, pose: &Pose) -> Result<Point> {
        Ok(self.weight_in(body, &body.articulate(pose)?))
    }
    pub(crate) fn weight_in(&self, body: &Body, frame: &Frame) -> Point {
        let (sum, mass) = self.segments.iter().fold(([0.; 3], 0.), |(sum, mass), s| {
            (
                add(sum, mul(s.centre(body, frame), s.mass_kg)),
                mass + s.mass_kg,
            )
        });
        mul(sum, 1. / mass)
    }
}

/// Lean by one number. Ankles go first, the pelvis follows and the spine comes last. The
/// hips undo the first two, which keeps each foot flat.
fn hinge(pose: &Pose, lean: f64) -> Pose {
    let give = |rate: f64| 1. - (-rate * lean).exp();
    let mut out = pose.clone();
    let mut room = PELVIS_DEG - pose.angle("pelvis");
    let legs = ["left", "right"].map(|side| {
        let [ankle, hip] = ["ankle", "hip"].map(|k| format!("{side}.{k}"));
        let bend = (ANKLE_DEG - pose.angle(&ankle)).max(0.) * give(2.);
        let thigh = pose.angle(&hip) - bend;
        room = softer(room, HIP_DEG - thigh);
        (pose.angle(&ankle) + bend, thigh, ankle, hip)
    });
    let tilt = room.max(0.) * give(1.);
    let bow = (SPINE_DEG - pose.angle("spine")).max(0.) * give(0.35);
    // The neck gives back most of the lean, so the eyes stay on what is ahead.
    let neck = pose.angle("neck");
    let raise = (NECK_DEG + neck).max(1e-3);
    for (key, value) in [
        ("pelvis", pose.angle("pelvis") + tilt),
        ("spine", pose.angle("spine") + bow),
        (
            "neck",
            neck - raise * (1. - (-0.7 * (tilt + bow) / raise).exp()),
        ),
    ] {
        out.angles_deg.insert(key.into(), value);
    }
    for (bend, thigh, ankle, hip) in legs {
        out.angles_deg.insert(ankle, bend);
        out.angles_deg.insert(hip, thigh + tilt);
    }
    out
}

impl Body {
    pub(crate) fn stance(&self) -> Result<&Stance> {
        if let Some(found) = self.stance.get() {
            return Ok(found);
        }
        let segments = self.mass_model()?.segments;
        let [front, back] = self
            .vertices
            .iter()
            .filter(|v| v[2] <= CONTACT_BAND_M)
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], v| {
                [a.min(v[1]), b.max(v[1])]
            });
        Ok(self.stance.get_or_init(|| Stance {
            segments,
            middle: 0.5 * (front + back),
            half: 0.5 * (back - front),
        }))
    }

    /// Lean until the centre of mass is well inside the feet. Weight that is already near
    /// their middle hardly moves, and the answer varies smoothly with the pose. Where the
    /// joints run out first, return the furthest lean.
    pub(crate) fn poised(&self, pose: &Pose) -> Result<Pose> {
        let stance = self.stance()?;
        let at = |lean: f64| -> Result<f64> {
            Ok(stance.weight(self, &hinge(pose, lean))?[1] - stance.middle)
        };
        let room = ROOM * stance.half;
        let goal = room * (at(0.)? / room).tanh();
        // More lean carries the weight forward, toward -Y.
        let (mut low, mut high) = (-0.25_f64, 4.);
        for _ in 0..44 {
            let middle = 0.5 * (low + high);
            if at(middle)? > goal {
                low = middle;
            } else {
                high = middle;
            }
        }
        Ok(hinge(pose, 0.5 * (low + high)))
    }

    /// Distance from the resting centre of mass to the nearer end of the feet. Negative
    /// once it is past them.
    pub(crate) fn poise_margin_m(&self, pose: &Pose) -> Result<f64> {
        let stance = self.stance()?;
        Ok(stance.half - (stance.weight(self, pose)?[1] - stance.middle).abs())
    }
}
