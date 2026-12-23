//! An arm that hangs straight down rests against the flank. Blending knows nothing of that and
//! pushes one through the other. Find where they overlap and let each give way by half, as soft
//! flesh does.
use super::{
    Pair,
    shoulder::{DOWN, Patch, direction},
};
use crate::{
    Body, Frame, Point, Side,
    math::{Q, add, arc, compose, cross, length, mul, rot, sub},
    shape::smooth,
};

/// The arm meets the flank below this angle to the side, in degrees.
const MEETS: f64 = 7.;
/// On a body of 1.8 m, in metres: air left between arm and flank, a cell of the map between them,
/// and the deepest overlap that is contact and not a pose out of reach.
const GAP: f64 = 0.0012;
const CELL: f64 = 0.005;
const DEEPEST: f64 = 0.06;
/// The top of the armpit runs from front to back this far from the midline of the drawn body.
const CREASE: f64 = 0.188;

pub(super) fn weight(body: &Body, frame: &Frame, joint: usize) -> f64 {
    let local = compose(frame.local[joint - 2], frame.local[joint]);
    let [x, y, z] = rot(local, direction(body, joint));
    if z >= 0. {
        return 0.;
    }
    let out = if joint == Side::Left.arm() { x } else { -x };
    let aside = out.atan2(-z).to_degrees();
    let lift = y.atan2(-z).to_degrees();
    // An arm that swings leaves the place where it touched.
    ((MEETS - aside) / MEETS).clamp(0., 1.) * smooth(lift.abs(), 45., 15.)
}

/// Turns of the trunk against the collarbone and of the upper arm, as for the reach fields.
pub(crate) fn reference(body: &Body, side: Side) -> (Q, Q) {
    (Q::identity(), arc(direction(body, side.arm()), DOWN))
}

/// A map of the space between arm and flank, seen from the side.
struct Map {
    low: [f64; 2],
    cell: f64,
    size: [usize; 2],
}

impl Map {
    fn place(&self, p: Point) -> [f64; 2] {
        [0, 1].map(|k| ((p[k + 1] - self.low[k]) / self.cell).clamp(0., self.size[k] as f64 - 1.))
    }

    fn at(&self, [i, j]: [usize; 2]) -> usize {
        i * self.size[1] + j
    }

    fn nearest(&self, p: Point) -> usize {
        self.at(self.place(p).map(|v| v.round() as usize))
    }

    fn read(&self, values: &[f64], p: Point) -> f64 {
        let at = self.place(p);
        let low = [0, 1].map(|k| (at[k] as usize).min(self.size[k] - 2));
        let [s, t] = [0, 1].map(|k| at[k] - low[k] as f64);
        let [i, j] = low;
        (1. - s) * ((1. - t) * values[self.at([i, j])] + t * values[self.at([i, j + 1])])
            + s * ((1. - t) * values[self.at([i + 1, j])] + t * values[self.at([i + 1, j + 1])])
    }

    /// Spread what is needed over the cells around it, and never below the need itself.
    fn spread(&self, need: &[f64]) -> Vec<f64> {
        let mut values = need.to_vec();
        for _ in 0..3 {
            let last = values.clone();
            for i in 0..self.size[0] {
                for j in 0..self.size[1] {
                    let here = last[self.at([i, j])];
                    let around: f64 = [
                        [i.saturating_sub(1), j],
                        [(i + 1).min(self.size[0] - 1), j],
                        [i, j.saturating_sub(1)],
                        [i, (j + 1).min(self.size[1] - 1)],
                    ]
                    .map(|at| last[self.at(at)])
                    .iter()
                    .sum();
                    let at = self.at([i, j]);
                    values[at] = need[at].max((4. * here + around) / 8.);
                }
            }
        }
        values
    }
}

pub(super) fn fit(body: &Body) -> Pair {
    let mut pair = Pair::default();
    let size = body.person.height_m / 1.8;
    for (side, rows) in [Side::Left, Side::Right].into_iter().zip(&mut pair.0) {
        let out = side.sign();
        let joint = side.arm();
        let long = length(sub(
            body.joints[joint + 2].head_m,
            body.joints[joint].head_m,
        ));
        let mut patch = Patch::new(body, side, reference(body, side));
        // From above the armpit down to the elbow.
        let near = |p: Point| (-1.1 * long..0.03 * size).contains(&p[2]);
        let (rings, mut faces) = patch.links(body, |s| near(s.blended));
        let beyond: Vec<_> = (patch.samples.iter())
            .map(|s| body.basis.points[s.index][0].abs() > CREASE)
            .collect();
        let of_arm = |face: &[usize; 3]| face.map(|i| beyond[i]);
        faces.retain(|f| {
            let [a, b, c] = of_arm(f);
            a == b && b == c && f.iter().all(|&i| near(patch.samples[i].blended))
        });
        let arms: Vec<_> = faces.iter().map(|f| of_arm(f)[0]).collect();
        let [mut low, mut high] = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
        for &i in faces.iter().flatten() {
            for k in 0..2 {
                let v = patch.samples[i].blended[k + 1];
                low[k] = low[k].min(v);
                high[k] = high[k].max(v);
            }
        }
        let cell = CELL * size;
        let map = Map {
            low: low.map(|v| v - 4. * cell),
            cell,
            size: [0, 1].map(|k| ((high[k] - low[k]) / cell) as usize + 10),
        };
        let mut shift = vec![0.; patch.samples.len()];
        for _ in 0..6 {
            // How far the flank comes out and the arm comes in, cell by cell.
            let cells = map.size[0] * map.size[1];
            let mut flank = vec![f64::NEG_INFINITY; cells];
            let mut arm = vec![f64::INFINITY; cells];
            for (face, &of_arm) in faces.iter().zip(&arms) {
                let corners = face.map(|i| add(patch.samples[i].blended, [shift[i], 0., 0.]));
                let [a, b, c] = corners;
                let n = cross(sub(b, a), sub(c, a));
                let toward = if of_arm { -out } else { out };
                if n[0] * toward <= 0.15 * length(n) {
                    continue;
                }
                let middle = |p, q| mul(add(p, q), 0.5);
                for p in [
                    a,
                    b,
                    c,
                    middle(a, b),
                    middle(b, c),
                    middle(c, a),
                    mul(add(a, add(b, c)), 1. / 3.),
                ] {
                    let (at, x) = (map.nearest(p), out * p[0]);
                    if of_arm {
                        arm[at] = arm[at].min(x);
                    } else {
                        flank[at] = flank[at].max(x);
                    }
                }
            }
            let need: Vec<_> = (flank.iter().zip(&arm))
                .map(|(flank, arm)| {
                    let over = flank - arm + GAP * size;
                    if (0. ..DEEPEST * size).contains(&over) {
                        over / 2.
                    } else {
                        0.
                    }
                })
                .collect();
            let need = map.spread(&need);
            for (i, s) in patch.samples.iter().enumerate() {
                if rings[i].is_empty() {
                    continue;
                }
                let p = add(s.blended, [shift[i], 0., 0.]);
                let (at, x) = (map.nearest(p), out * p[0]);
                let of_arm = beyond[i];
                // The facing skin gives way. Flesh behind it follows less.
                let behind = if of_arm { x - arm[at] } else { flank[at] - x };
                let follow = if behind.is_finite() {
                    smooth(behind, 0.045 * size, 0.004 * size)
                } else {
                    1.
                };
                let ends = smooth(s.blended[2], -1.05 * long, -0.85 * long);
                let way = if of_arm { out } else { -out };
                shift[i] += way * follow * ends * map.read(&need, p);
            }
            for _ in 0..2 {
                let last = shift.clone();
                for (i, ring) in rings.iter().enumerate().filter(|(_, r)| !r.is_empty()) {
                    let around: f64 = ring.iter().map(|&(j, part, _)| part * last[j]).sum();
                    shift[i] = 0.5 * (last[i] + around);
                }
            }
        }
        for (s, x) in patch.samples.iter_mut().zip(shift) {
            s.point[0] += x;
        }
        patch.finish(rows);
    }
    pair
}

#[cfg(test)]
mod tests {
    use crate::{
        Body, Pose, Side,
        basis::Region,
        math::{add, dot, mul, normals, sub, unit},
        parse,
    };

    /// Points of the upper arm that lie inside other skin, and how deep. Skin may touch skin, so
    /// half a millimetre does not count.
    fn buried(b: &Body, edits: &[&str]) -> (usize, f64) {
        let mut pose = Pose::preset("stand").unwrap();
        for edit in edits {
            pose.edit(edit).unwrap();
        }
        let frame = b.pose(&pose).unwrap();
        let skin = b.collider(&frame).unwrap();
        let points = skin.vertices();
        let normals = normals(points, b.triangles());
        let [top, end] = [0, 2].map(|k| frame.heads()[Side::Left.arm() + k]);
        let way = unit(sub(end, top));
        let size = b.person.height_m / 1.8;
        let mut out = (0, 0f64);
        for (i, &p) in points.iter().enumerate() {
            let along = dot(sub(p, top), way) / size;
            if b.basis.regions[i] != Region::Arm || p[0] < 0. || !(0.05..0.28).contains(&along) {
                continue;
            }
            let hit = skin.query(add(p, mul(normals[i], 3e-4))).unwrap();
            if hit.signed_distance_m < -5e-4 {
                out = (out.0 + 1, out.1.max(-hit.signed_distance_m));
            }
        }
        out
    }

    /// Without the field 60 to 200 pairs of triangles crossed here, up to 9 mm deep.
    #[test]
    fn a_hanging_arm_rests_on_the_flank_and_does_not_sink_in() {
        std::thread::scope(|s| {
            for desc in [
                "28y man 180cm 78kg",
                "28y man 178cm 78kg 8% body fat",
                "26y woman 165cm 60kg",
                "8y boy 128cm 26kg",
            ] {
                s.spawn(move || {
                    let b = Body::fit(&parse(desc).unwrap()).unwrap();
                    for aside in [0, 2, 4, 6, 8] {
                        let edit = format!("left.abduct={aside}");
                        let (count, deep) = buried(&b, &[&edit]);
                        println!("{desc} {aside} {count} {deep}");
                        assert_eq!(count, 0, "{desc} {aside} {deep}");
                    }
                });
            }
        });
    }
}
