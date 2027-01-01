//! Preserve a little thickness around the finger hinges in a closing fist.
//!
//! Blending the palm with the rotated proximal phalanx shortens the
//! distance from the skin to the joint on both sides. The palm side also
//! folds over the finger. Carry more of the pad than the skin on the back
//! of the knuckle. The middle crease needs support only on the pad side.
use super::Pair;
use crate::{
    Body, Frame, Point, Side,
    basis::Region,
    hand::ROOTS,
    math::{cross, dot, mul, sub, unit},
    shape::{bump, smooth},
};

pub(super) fn weight(frame: &Frame, side: Side) -> f64 {
    // Work on the solved local joints. Rotating the arm or the wrist
    // cannot drive these fields. Leave an isolated bend or pinch alone.
    let mut bend = 1_f64;
    for &root in &ROOTS[1..] {
        let s = |i: usize| {
            let q = frame.local[side.arm() + root + i];
            (q.x * q.x + q.y * q.y + q.z * q.z).sqrt()
        };
        // Sines of half the angles on the curl path, in degrees.
        // A loose little finger can curl 35 degrees in a resting hand.
        // Wait until every base joint has flexed through 36 degrees.
        let start = 18_f64.to_radians().sin();
        let full = 36_f64.to_radians().sin();
        let hinge = smooth(s(0), start, full);
        let tip = smooth(s(2), 7.5_f64.to_radians().sin(), 18_f64.to_radians().sin());
        let middle = smooth(s(1), 10_f64.to_radians().sin(), 24_f64.to_radians().sin());
        bend = bend.min(hinge.min(tip).min(middle));
        if bend == 0. {
            return 0.;
        }
    }
    bend
}

struct Hand {
    line: Point,
    back: Point,
    across: Point,
    unit: f64,
    hinges: [[Point; 2]; 4],
}

impl Hand {
    fn new(body: &Body, side: Side) -> Self {
        let axes = body.hand_axes(side);
        let line = axes.line;
        let back = mul(axes.palm, -1.);
        let across = unit(cross(back, line));
        let at = |i: usize| body.joints[side.arm() + i].head_m;
        Self {
            line,
            back,
            across,
            unit: body.palm_length(side) / 100.,
            hinges: std::array::from_fn(|i| {
                let first = ROOTS[i + 1];
                [at(first), at(first + 1)]
            }),
        }
    }

    /// Distances in hundredths of this palm's length. Take the strongest
    /// response near a web so adjacent digits do not inflate it twice.
    fn shift(&self, p: Point) -> Point {
        let mut peak = 0_f64;
        for joints in &self.hinges {
            for (k, &joint) in joints.iter().enumerate() {
                let d = mul(sub(p, joint), 1. / self.unit);
                let along = dot(d, self.line);
                let across = dot(d, self.across);
                if along.abs() >= 41. || across.abs() >= 23. {
                    continue;
                }
                let height = dot(d, self.back);
                let depth = if k == 0 {
                    let size = if height < 0. { 3.6 } else { 1.2 };
                    size * bump(along, 0., 15.)
                        * bump(across, 0., 10.8)
                        * smooth(height.abs(), 0., 9.)
                } else {
                    1.2 * bump(along, 0., 10.) * bump(across, 0., 8.) * smooth(-height, 0., 6.)
                };
                let depth = depth * smooth(along.abs(), 41., 31.) * smooth(across.abs(), 23., 18.);
                if depth > peak.abs() {
                    peak = depth.copysign(height)
                }
            }
        }
        mul(self.back, peak * self.unit)
    }
}

pub(super) fn fit(body: &Body) -> Pair {
    let hands = [Side::Left, Side::Right].map(|side| Hand::new(body, side));
    let mut out = Pair::default();
    for (i, &region) in body.basis.regions.iter().enumerate() {
        let [x, _, z] = body.basis.points[i];
        if region != Region::Arm || z >= 0.92 {
            continue;
        }
        let side = usize::from(x < 0.);
        let by = hands[side].shift(body.vertices[i]);
        if by != [0.; 3] {
            out.0[side].push((i as u32, by));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, Pose, parse};

    #[test]
    fn support_belongs_to_the_closing_hand_and_releases_with_it() {
        for who in [EXAMPLE_ADULT, EXAMPLE_CHILD, "28y man 178cm 56kg"] {
            let b = Body::fit(&parse(who).unwrap()).unwrap();
            let mut pose = Pose::preset("stand").unwrap();
            let controls = |p: &Pose| b.envelope_weights(&b.pose(p).unwrap());
            let rest = controls(&pose);
            let keys = super::super::KNUCKLE;
            assert_eq!(keys.map(|i| rest[i]), [0.; 2]);
            for side in [Side::Left, Side::Right] {
                let key = keys[usize::from(side == Side::Right)];
                for digit in ["index", "middle", "ring", "little"] {
                    assert_eq!(controls(&pose)[key], 0.);
                    pose.set(&format!("{}.{digit}", side.name()), 90.).unwrap();
                }
                let w = controls(&pose);
                assert!(w[key] > 0.999);
                assert_eq!(
                    keys.map(|i| w[i]).into_iter().filter(|&x| x > 0.).count(),
                    1
                );
                let mut isolated = [0.; super::super::NAMES.len()];
                isolated[key] = w[key];
                let mut relief = [0_f64; 2];
                let palm = b.hand_axes(side).palm;
                for (i, &p) in b.envelope_bind(isolated).iter().enumerate() {
                    let d = sub(p, b.vertices[i]);
                    if d == [0.; 3] {
                        continue;
                    }
                    let [x, _, z] = b.basis.points[i];
                    assert!(x * side.sign() > 0. && z < 0.92);
                    assert_eq!(b.basis.regions[i], Region::Arm);
                    let h = dot(d, palm) / b.palm_length(side);
                    let bound = &mut relief[usize::from(h < 0.)];
                    *bound = bound.max(h.abs());
                }
                assert!(relief[0] > 0.02 && relief[0] <= 0.0361);
                assert!(relief[1] > 0.005 && relief[1] <= 0.0121);
                pose = Pose::preset("stand").unwrap();
                assert_eq!(controls(&pose), rest);
            }
        }
    }
}
