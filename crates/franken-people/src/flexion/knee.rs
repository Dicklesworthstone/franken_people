//! Articulate the posterior knee in the plane halfway between the thigh
//! and shank. Blending rotations shrinks the available depth in this plane.
//! Pull a shaped fold back into bind coordinates at three flexion angles.
//! These are surface displacements, without contact forces or bone motion.
use crate::{
    Body, Point,
    basis::Region,
    math::{add, mul, sub},
    shape::{bump, smooth},
};

pub(crate) struct Knees {
    sides: [Vec<(u32, [Point; 3])>; 2],
}

pub(crate) fn knots() -> [f64; 3] {
    [0.5, 58_f64.to_radians().sin(), 65_f64.to_radians().sin()]
}

// The first target is proportional to sin(theta/2) throughout. Additional
// targets interpolate the residual at 116 and 130 degrees on the same scale.
pub(crate) fn weights(s: f64) -> [f64; 3] {
    let [a, b, c] = knots();
    // The sine in the local quaternion and the constant-folded sine at
    // the same angle can be adjacent floats on Wasm. Give that shared
    // endpoint one representation so a 116 degree clip never allocates
    // the deep-flexion buffers. Preserve the continuous primary driver.
    let ramp = |lo: f64, hi: f64| {
        if s <= lo.next_up() {
            0.
        } else if s >= hi.next_down() {
            1.
        } else {
            (s - lo) / (hi - lo)
        }
    };
    [s, ramp(a, b), ramp(b, c)]
}

struct Section {
    sin: f64,
    cos: f64,
    depth: f64,
    outer: f64,
    width: f64,
    spread: f64,
    gap: f64,
    front: f64,
    slide: f64,
    cushion: f64,
    stocky: f64,
}

impl Section {
    // Distances in mm in the 1800 mm chart. The longitudinal gap is
    // between two material rows, not an anatomical separation.
    fn offset(&self, [x, y, z]: Point, relative: Point, lower: f64) -> Point {
        let u = x.abs() - 98.;
        let d = z - 501.;
        let side = smooth(u, -1., 33.);
        let band = bump(d, 0., self.width);
        let c = self.cos;
        let r = self.sin * (2. * lower - 1.);
        // Keep the back of the distal thigh with the femur as the shin
        // swings. Remove part of the shank contribution in the bisector
        // plane. The rotated offsets differ by 2 sin(theta/2) times the
        // perpendicular to the vector from the knee.
        let posterior = smooth(y, -10., 35.);
        let back = posterior * smooth(u, 55., -17.);
        let thigh = back * smooth(d, 10., 80.) * smooth(d, 270., 178.);
        let unwind = 2. * self.sin * 0.52 * thigh * lower;
        // Moving the fold toward the calf also moves skin away from
        // the proximal tibia and fibula. Carry depth across both heads.
        let flexion = self.sin * self.sin;
        let cushion = self.cushion * posterior * flexion * bump(d, -21., 116.);
        let [_, mid, deep] = knots();
        // At the last bend the shank comes up against the thigh. Carry
        // the back of the joint around both heads and move the adjoining
        // banks together. Adding depth to the calf alone pinches the fold.
        let terminal = smooth(self.sin, mid, deep) * smooth(y, -12., 33.);
        let crown = 16. * terminal * bump(d, 0., 130.) * bump(u, -6., 77.);
        let carry = (3.5 - 1.5 * self.stocky) * terminal * bump(d, -36., 109.) * bump(u, -15., 60.);
        let radial = self.depth * (1. + self.outer * side) * band * smooth(y, -18., 36.)
            + unwind * relative[2]
            + cushion
            + crown;
        let axial = relative[2] * c + relative[1] * (r - unwind);
        let need = self.gap * (d.abs() / 41.).tanh() - d.signum() * axial;
        let open = 0.5
            * (need + need.hypot(1.3))
            * d.signum()
            * smooth(d.abs(), 0., 21.)
            * smooth(d.abs(), 303., 220.)
            * smooth(y, -30., 24.);
        // Translate both banks of the fold towards the calf together.
        // Compressing just one bank can reverse the order of the rows.
        let slide = self.slide * back * flexion * bump(d, 0., 233.);
        // A full medial thigh needs more room near the adductors. Carry
        // the opposite surface with it, then separate the outer contacts
        // farther from the hinge where the two bulges meet at full bend.
        let medial = 5.25 * flexion * bump(u, -28., 34.) * bump(d, 0., 292.);
        let clearance = 3.
            * smooth(self.sin, mid, deep)
            * smooth(d.abs(), 50., 135.)
            * d.signum()
            * bump(d.abs(), 197., 63.)
            * bump(u, 8., 52.);
        // The calf approaches the fold as the shank flexes. Ease off
        // near the last knot, where the two banks are already close.
        let calf = (10.5 * bump(d, -69., 77.5) + 4.2 * bump(d, 3., 63.))
            * (1. + 0.45 * self.stocky)
            * flexion
            * posterior
            * bump(u, -2., 51.)
            * (1. - smooth(self.sin, mid, deep));
        let lift = open - unwind * relative[1] - slide
            + calf
            + carry
            + self.stocky * posterior * (clearance - medial);
        // Invert the local 2 by 2 blend [c, -r; r, c]. Even at the last
        // knot the determinant is at least cos(65 degrees)^2.
        let det = c * c + r * r;
        let dy = (c * radial + r * lift) / det;
        let dz = (c * lift - r * radial) / det;
        let dx = self.spread * bump(u, 51., 28.) * smooth(y, -23., 34.) * band;
        let anterior = self.front * smooth(y, 8., -48.) * bump(d, 11., 56.);
        [x.signum() * dx, dy - anterior, dz]
    }

    /// The stretch across the hinge that puts skin in front of the knee back at its distance from
    /// the hinge once `moved`, everything else that displaces it at this knot, has been added.
    /// Blending the turns of thigh and shank scales an offset across the hinge by the root of
    /// `kept`: a point that both carry evenly comes 13% closer at 60 degrees. What else moves the
    /// front only made up for that on average, so the kneecap ended in a V with a notch below it.
    fn round(&self, y: f64, relative: Point, lower: f64, moved: Point) -> Point {
        let [_, ay, az] = relative;
        let [_, my, mz] = moved;
        let far = ay.hypot(az);
        // Close to the hinge the distance says little, so stay with the front of the joint.
        let front = smooth(y, 8., -48.) * smooth(far, 20., 40.);
        if front == 0. {
            return [0.; 3];
        }
        let kept = 1. - 4. * lower * (1. - lower) * self.sin * self.sin;
        // Solve |t a + m| = |a| / sqrt(kept) for the share t of the offset a from the hinge.
        let along = ay * my + az * mz;
        let room = along * along + far * far * (far * far / kept - my * my - mz * mz);
        if room < 0. {
            return [0.; 3];
        }
        let stretch = front * ((room.sqrt() - along) / (far * far) - 1.);
        [0., stretch * ay, stretch * az]
    }
}

impl Knees {
    pub(super) fn fit(body: &Body) -> Self {
        let [a, b, c] = knots();
        let scale = body.person.height_m / 1800.;
        let young = 1. - body.shape.adult;
        let lean = body.shape.slender;
        let section = |sin: f64, depth, outer, width, spread, gap, front| Section {
            sin,
            cos: (1. - sin * sin).sqrt(),
            depth: depth * (1. + 0.1 * body.shape.stocky),
            outer,
            width,
            spread,
            gap,
            front,
            slide: 14. + 13. * body.shape.stocky + 6. * young,
            cushion: 12. + 9. * body.shape.stocky,
            stocky: body.shape.stocky,
        };
        let cuts = [
            section(a, 9.6, 0.60, 100., 3., 2., 2.6 * young),
            section(b, 32.8, 0.48, 118., 8., 4., 9.6 * young + 2.3 * lean),
            section(c, 50., 0.32, 128., 9., 5., 20. * young + 9. * lean + 2.),
        ];
        let mut sides = [Vec::new(), Vec::new()];
        for (i, (&p, row)) in body.basis.points.iter().zip(body.skin()).enumerate() {
            if body.basis.regions[i] != Region::Leg || !(0.201..0.810).contains(&p[2]) {
                continue;
            }
            let side = usize::from(p[0] < 0.);
            let joint = 4 + 20 * side;
            let lower = row
                .joints
                .iter()
                .zip(row.weights)
                .find_map(|(&j, w)| (j as usize == joint).then_some(w))
                .unwrap_or(0.);
            let q = p.map(|v| v * 1000.);
            let pos = mul(sub(body.vertices[i], body.joints[joint].head_m), 1. / scale);
            let taper = smooth(q[2], 810., 640.) * smooth(q[2], 201., 306.);
            // The adult volume model moves the same skin on the same channel, by the sine.
            let push = mul(
                super::knee_push(q),
                body.shape.adult * body.shape.transverse,
            );
            let [near, mid, deep] = cuts.each_ref().map(|k| {
                let offset = k.offset(q, pos, lower);
                let moved = add(mul(offset, taper), mul(push, k.sin));
                let round = k.round(q[1], pos, lower, moved);
                let cut = mul(offset, taper * scale);
                if round == [0.; 3] {
                    cut
                } else {
                    add(cut, mul(round, scale))
                }
            });
            let first = mul(near, 1. / a);
            let fold = sub(mid, mul(first, b));
            let last = sub(sub(deep, mid), mul(first, c - b));
            if [first, fold, last] != [[0.; 3]; 3] {
                sides[side].push((i as u32, [first, fold, last]));
            }
        }
        Self { sides }
    }

    pub(super) fn apply(&self, points: &mut [Point], side: usize, weights: [f64; 3]) {
        for &(i, deltas) in &self.sides[side] {
            let p = &mut points[i as usize];
            for (d, w) in deltas.into_iter().zip(weights) {
                if w != 0. {
                    *p = add(*p, mul(d, w));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        EXAMPLE_ADULT, EXAMPLE_CHILD, Pose,
        math::{Q, rot},
        parse,
        rig::inverse,
    };

    /// Skin in front of the knee that thigh and shank share keeps its distance from the hinge at
    /// the knots. Blending their turns alone brings it 13% closer at 60 degrees and 47% at 116.
    #[test]
    fn the_front_of_a_bent_knee_keeps_its_distance_from_the_hinge() {
        for desc in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
            let body = Body::fit(&parse(desc).unwrap()).unwrap();
            let scale = body.person.height_m / 1.8;
            for (angle, blend) in [(60., 0.9), (116., 0.6)] {
                let mut pose = Pose::preset("stand").unwrap();
                pose.set("left.knee", angle).unwrap();
                pose.set("right.knee", angle).unwrap();
                let frame = body.pose(&pose).unwrap();
                let mut linear = frame.clone();
                // The same turns and weights without any correction.
                linear.local.fill(Q::identity());
                let [rounded, blended] = [&frame, &linear].map(|f| body.skin_frame(f).unwrap());
                for joint in [4, 24] {
                    // Distance across the hinge, in the frame of the thigh.
                    let thigh = inverse(frame.world[joint - 1]);
                    let across = |p: Point| p[1].hypot(p[2]);
                    let (bind, posed) = (body.joints[joint].head_m, frame.heads[joint]);
                    let mut range = [[f64::INFINITY, 0.]; 2];
                    let mut count = 0;
                    for (i, row) in body.skin().iter().enumerate() {
                        let lower = row
                            .joints
                            .iter()
                            .zip(row.weights)
                            .find_map(|(&j, w)| (j as usize == joint).then_some(w))
                            .unwrap_or(0.);
                        let from = sub(body.vertices[i], bind);
                        // Where the rounding applies in full.
                        let front = body.basis.points[i][1] < -0.048 && across(from) > 0.04 * scale;
                        let side = (body.vertices[i][0] > 0.) == (joint == 4);
                        if body.basis.regions[i] != Region::Leg
                            || !front
                            || !side
                            || !(0.3..0.7).contains(&lower)
                        {
                            continue;
                        }
                        count += 1;
                        for (k, skin) in [&rounded, &blended].into_iter().enumerate() {
                            let r = across(rot(thigh, sub(skin[i], posed))) / across(from);
                            range[k] = [range[k][0].min(r), range[k][1].max(r)];
                        }
                    }
                    let id = format!("{desc} {angle} {joint}: {count} {range:?}");
                    assert!(count > 20, "{id}");
                    assert!(range[1][0] < blend, "{id}");
                    assert!(range[0][0] > 0.98 && range[0][1] < 1.02, "{id}");
                }
            }
        }
    }

    #[test]
    fn fold_activation_at_the_shared_knots() {
        for (i, k) in knots().into_iter().enumerate() {
            for s in [k.next_down(), k, k.next_up()] {
                assert_eq!(weights(s), [s, f64::from(i >= 1), f64::from(i == 2)]);
            }
        }
        let at = |degrees: f64| weights((degrees * 0.5).to_radians().sin());
        assert_eq!(at(59.999)[1], 0.);
        assert!(at(60.001)[1] > 0.);
        assert!(at(115.999)[1] < 1.);
        assert_eq!(at(115.999)[2], 0.);
        assert!(at(116.001)[2] > 0.);
        assert!(at(129.999)[2] < 1.);
    }
}
