//! Follow the centre of the original Sculta tear sweeps. Seat each root
//! in the fitted lid roll, then grow out in the anterior direction.
use super::{Dice, Groomer, LidRoot, Look, Part};
use crate::{
    Point,
    math::{add, mix, mul, sub, unit},
    shape::smooth,
};
use std::collections::HashMap;

/// A small anterior depth query on the actual neutral skin, in fitted mm.
/// The nearest vertex normal can point into the fold on the opposite bank.
#[derive(Default)]
pub(super) struct Lids {
    cells: HashMap<[i32; 2], Vec<Facet>>,
}

#[derive(Clone, Copy)]
struct Facet {
    indices: [u32; 3],
    points: [Point; 3],
}

fn cell([x, _, z]: Point) -> [i32; 2] {
    [x, z].map(|v| (v / 2.).floor() as i32)
}

impl Lids {
    pub(super) fn new(face: &Part, skin: &[Point]) -> Self {
        let mut lids = Self::default();
        for &indices in &face.faces {
            let [x, y, z] = face.rest_mm[indices[0] as usize];
            if y < -20. && (4. ..68.).contains(&x.abs()) && (1666. ..1720.).contains(&z) {
                lids.insert(indices, indices.map(|i| skin[i as usize]));
            }
        }
        lids
    }

    fn insert(&mut self, indices: [u32; 3], tri: [Point; 3]) {
        let [a, b, c] = tri.map(cell);
        for x in a[0].min(b[0]).min(c[0])..=a[0].max(b[0]).max(c[0]) {
            for z in a[1].min(b[1]).min(c[1])..=a[1].max(b[1]).max(c[1]) {
                self.cells.entry([x, z]).or_default().push(Facet {
                    indices,
                    points: tri,
                });
            }
        }
    }

    pub(super) fn front(&self, p: Point) -> Option<f64> {
        self.surface(p).map(|(y, _)| y)
    }

    fn surface(&self, p: Point) -> Option<(f64, LidRoot)> {
        let det = |u: Point, v: Point| u[0] * v[2] - u[2] * v[0];
        self.cells
            .get(&cell(p))?
            .iter()
            .filter_map(|face| {
                let [a, b, c] = face.points;
                let (u, v, d) = (sub(b, a), sub(c, a), sub(p, a));
                let area = det(u, v);
                if area == 0. {
                    return None;
                }
                let (s, t) = (det(d, v) / area, det(u, d) / area);
                (s >= 0. && t >= 0. && s + t <= 1.).then_some((
                    a[1] + s * u[1] + t * v[1],
                    LidRoot {
                        triangle: face.indices,
                        weights: [1. - s - t, s, t],
                    },
                ))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

/// Neighbouring follicles share a direction and meet near the tips. Walk
/// unequal groups from nose to temple, retaining the order of the roots.
/// Each group owns one interval of the fitted tear sweep.
struct Fan {
    end: u32,
    centre: f64,
    gather: f64,
    reach: f64,
    rake: f64,
    curl: f64,
}

impl Fan {
    fn grow(dice: &mut Dice, first: u32, count: u32, upper: bool) -> Self {
        let n = if upper {
            3 + (dice.next() * 6.) as u32
        } else {
            2 + (dice.next() * 4.) as u32
        };
        let end = (first + n).min(count);
        Self {
            end,
            centre: (f64::from(first) + f64::from(end - first) * dice.between(0.34, 0.66))
                / f64::from(count),
            gather: dice.between(0.09, 0.35),
            reach: dice.between(0.85, 1.13),
            rake: dice.between(-0.16, 0.16),
            curl: dice.between(-0.11, 0.10),
        }
    }

    fn seat(&self, u: f64) -> f64 {
        0.046 + 0.938 * (u + (self.centre - u) * self.gather)
    }
}

/// Offset from the centre of the wet sweep in fitted millimetres.
/// Use staggered roots across the bank. At the temple the outer lip
/// turns under the shelf when shut, so start farther from the fold.
fn row_offset(span: f64, upper: bool, u: f64, dice: &mut Dice) -> f64 {
    let place = if upper { 0.040 } else { 0.034 };
    let stagger = match dice.next() {
        x if x < 0.28 => -0.006,
        x if x < 0.79 => 0.,
        _ => 0.006,
    };
    span * (place + stagger + 0.005 * dice.swing() + 0.009 * smooth(u, 0.62, 0.92))
}

// The two lids share the same section convention in tools/sculpt/ocular.py.
const RING: usize = 10;

pub(super) fn centreline(at: &[Point]) -> Vec<Point> {
    let (rings, tail) = at.as_chunks::<RING>();
    debug_assert!(tail.is_empty());
    debug_assert_eq!(rings.len(), 60);
    rings
        .iter()
        .map(|row| mul(row.iter().copied().fold([0.; 3], add), 1. / RING as f64))
        .collect()
}

/// Where the arched strip of follicles turns into sparse vellus hair.
/// Measure along the fitted upper bank, since cheek, brow and lid do
/// not widen together. Long fibres can grow beyond either end.
pub(super) fn brow_bed(upper: &[Point], root: Point) -> f64 {
    let first = upper[0];
    let last = upper[upper.len() - 1];
    let side = (last[0] - first[0]).signum();
    let width = side * (last[0] - first[0]);
    let x = side * (root[0] - first[0]) / width;
    let extent = smooth(x, -0.48, -0.32) * smooth(x, 1.47, 1.18);
    if extent == 0. {
        return 0.;
    }
    let i = upper.partition_point(|p| side * (p[0] - root[0]) < 0.);
    let bank = if i == 0 {
        first[2]
    } else if i == upper.len() {
        last[2]
    } else {
        let [a, b] = [upper[i - 1], upper[i]];
        let t = (root[0] - a[0]) / (b[0] - a[0]);
        a[2] + t * (b[2] - a[2])
    };
    let rise = (root[2] - bank) / width;
    extent * smooth(rise, 0.18, 0.41) * smooth(rise, 0.99, 0.87)
}

impl Groomer<'_> {
    pub(super) fn lashes(&mut self, film: &Part, at: &[Point], upper: bool) {
        const ROWS: usize = 6;
        let centre = centreline(at);
        let side = film.rest_mm[0][0].signum();
        let up = if upper { 1. } else { -1. };
        let count = if upper { 118 } else { 64 };
        let seed =
            self.growth.follicles ^ 0x1A5 ^ (u64::from(upper) << 20) ^ (u64::from(side < 0.) << 26);
        let width_mm = (centre[centre.len() - 1][0] - centre[0][0]).abs();
        let mut groups = Dice::new(seed ^ 0x7A5F_E447);
        let mut tuft = Fan::grow(&mut groups, 0, count, upper);
        for i in 0..count {
            if i == tuft.end {
                tuft = Fan::grow(&mut groups, i, count, upper);
            }
            let mut dice = Dice::new(seed ^ (u64::from(i) << 3));
            let u = (f64::from(i) + 0.5 + 0.43 * dice.swing()) / f64::from(count);
            let t = tuft.seat(u) * (centre.len() - 1) as f64;
            let j = t.floor() as usize;
            let mut root = mix(centre[j], centre[j + 1], t.fract());
            root[2] += up * row_offset(width_mm, upper, u, &mut dice);
            let Some((y, pin)) = self.lids.surface(root) else {
                continue;
            };
            let rest = pin.at(&self.face.rest_mm);
            root[1] = y + 0.11 * self.scale;

            // The longest lashes sit a little past the pupil. The fine,
            // short shafts lose the shared curl and fill out the roots.
            let young = dice.next() < if upper { 0.20 } else { 0.32 };
            let span = if upper {
                3.24 + 4.57 * smooth(u, 0.026, 0.58)
            } else {
                1.92 + 2.21 * smooth(u, 0.06, 0.57)
            } * dice.between(0.74, 1.14)
                * tuft.reach
                * if young { dice.between(0.51, 0.71) } else { 1. }
                * (1. - 0.38 * smooth(u, 0.73, 1.))
                * self.scale;
            let temple = smooth(u, 0.57, 1.);
            // Sweep along the tangent rather than bending a straight
            // shaft at its tip. Neighbours share pitch and direction.
            let fan = side * (1.24 * (u - 0.37) + 0.40 * temple + 0.11 * dice.swing() + tuft.rake);
            let axis = unit([fan, -1., 0.]);
            // The upper shafts clear the rim then arch towards the
            // temple. The lower shafts turn down later and less evenly.
            let slope = if upper {
                -0.027 + 0.026 * temple
            } else {
                -0.30
            } + 0.163 * dice.swing();
            let turn = if upper { 0.45 - 0.16 * temple } else { -0.59 }
                + (if upper { 0.28 } else { 0.38 }) * dice.swing()
                + if young { 0. } else { 1.47 * tuft.curl };
            // A slight lateral bow keeps neighbouring shafts from
            // lying exactly on the shared direction of the fan.
            let bow =
                0.086 * span * (2. * crate::portrait::micro::grain(i as i32, seed as i32) - 1.);
            let gather = (tuft.centre - u) * width_mm * (1. - tuft.gather);
            let step = span / (ROWS - 1) as f64;
            let mut path = [root; ROWS];
            let mut at = root;
            let mut previous = root[1];
            for (k, p) in path.iter_mut().enumerate().skip(1) {
                let s = k as f64 / (ROWS - 1) as f64;
                let half = (k as f64 - 0.5) / (ROWS - 1) as f64;
                let (upward, ahead) = (slope + turn * half * (1.28 - 0.28 * half)).sin_cos();
                at = add(at, mul(axis, step * ahead));
                at[2] += upward * step;
                *p = at;
                p[0] += side
                    * ((0.107 * temple * span + 0.73 * gather) * s * s + bow * 4. * s * (1. - s));
                if let Some(front) = self.lids.front(*p) {
                    p[1] = p[1].min(front - 0.32 * self.scale);
                }
                p[1] = p[1].min(previous - 0.22 * self.scale);
                previous = p[1];
            }
            // A radial scalp normal can line up with a lash and reverse
            // its ribbon. Use a stable direction across the lid instead.
            let facing = [0.64 * dice.swing(), -0.28, -up];
            let width = if upper { 0.072 } else { 0.052 } * if young { 0.63 } else { 1. };
            // Keep the pigment draws independent of placement and curl.
            let base = mul(self.growth.colour, dice.between(0.16, 0.35));
            let mut pigment = Dice::new(seed ^ 0xC5E7 ^ (u64::from(i) << 3));
            let colour = if pigment.next() < self.growth.lash_grey {
                super::linear([153., 148., 141.])
            } else {
                base
            };
            let look = Look {
                width: width * dice.between(0.69, 1.13) * (1. - 0.24 * temple) * self.scale,
                taper: 0.084,
                root: colour,
                tip: mul(colour, 1.2),
                twist: 0.,
            };
            let k = t.round() as usize * RING;
            let first = self.out.at.len();
            self.out.push(
                &path,
                |_, _| facing,
                &look,
                (&film.joints[k * 4..k * 4 + 4], film.weights[k]),
            );
            self.out.rooted(first, rest, root, Some(pin));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brow_bed_follows_the_fitted_arc_on_both_sides() {
        for side in [-1., 1.] {
            let surface = |x: f64, h: f64| [side * x, -80., 1650. + h];
            let rim = [
                surface(21., 0.),
                surface(26., 3.),
                surface(32., 4.),
                surface(41., 1.),
            ];
            let bed = |x, h| brow_bed(&rim, surface(x, h));
            assert_eq!(bed(13., 12.), bed(13., 15.));
            assert!(bed(14., 13.) > bed(13., 13.) && bed(13., 13.) > 0.);
            assert!(bed(45., 15.) > bed(49., 15.) && bed(49., 15.) > 0.);
            assert_eq!(bed(29., 15.), 1.);
            assert!(bed(29., 22.) > 0. && bed(29., 22.) < 1.);
            for (x, h) in [(11., 13.), (51., 14.), (29., 23.5), (29., 4.), (45., 21.)] {
                assert_eq!(bed(x, h), 0.);
            }
        }
    }

    #[test]
    fn neighbouring_fans_keep_their_root_order_and_stay_on_the_fitted_bank() {
        for seed in 0..128 {
            for (count, upper) in [(118, true), (64, false)] {
                let mut groups = Dice::new(seed);
                let mut hairs = Dice::new(seed ^ 0x7A5F_E447);
                let mut fan = Fan::grow(&mut groups, 0, count, upper);
                let mut previous = 0.;
                let mut min_width = f64::INFINITY;
                let mut max_width: f64 = 0.;
                for i in 0..count {
                    if i == fan.end {
                        fan = Fan::grow(&mut groups, i, count, upper);
                    }
                    // Both extremes of the random displacement. Comparing
                    // midpoints alone would miss an inversion across a gap.
                    let at = |j| fan.seat((f64::from(i) + j) / f64::from(count));
                    let (lo, hi) = (at(0.07), at(0.93));
                    assert!(previous < lo && lo < hi && hi < 1.);
                    previous = hi;
                    min_width = min_width.min(hi - lo);
                    max_width = max_width.max(hi - lo);
                    for span in [13., 19.55, 24.] {
                        let offset = row_offset(span, upper, lo, &mut hairs);
                        assert!(offset > 0. && offset < span / 16.);
                    }
                }
                assert!(max_width > 1.1 * min_width);
            }
        }
    }

    #[test]
    fn the_forward_roll_shields_the_deeper_fold() {
        let mut lids = Lids::default();
        lids.insert([0, 1, 2], [[-3., 1., -1.], [3., 1., -1.], [0., 1., 4.]]);
        lids.insert([3, 4, 5], [[0., -3., 4.], [3., -2., -1.], [-3., -2., -1.]]);
        lids.insert([6, 7, 8], [[0., -8., 0.], [0., -9., 0.], [0., -10., 2.]]);
        let (depth, root) = lids.surface([0., 5., 1.5]).unwrap();
        assert_eq!(depth, -2.5);
        assert_eq!(root.triangle, [3, 4, 5]);
        assert_eq!(root.weights, [0.5, 0.25, 0.25]);
        let mut shifts = [[0.; 3]; 9];
        shifts[3] = [0., 1., -2.];
        shifts[5] = [0.4, 0., -3.];
        assert_eq!(root.at(&shifts), [0.1, 0.5, -1.75]);
        assert_eq!(lids.front([-3., 0., -1.]), Some(-2.));
        assert_eq!(lids.front([-2., 0., 3.]), None);
        assert_eq!(lids.front([9., 0., 0.]), None);
    }
}
