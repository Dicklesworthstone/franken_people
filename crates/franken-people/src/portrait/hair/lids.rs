//! Follow the centre of the original Sculta tear sweeps. Seat each root
//! in the fitted lid roll, then grow out in the anterior direction.
use super::{Dice, Groomer, Look, Part};
use crate::{
    Point,
    math::{add, mix, mul, sub, unit},
    shape::smooth,
};
use std::{collections::HashMap, f64::consts::TAU};

/// A small anterior depth query on the actual neutral skin, in fitted mm.
/// The nearest vertex normal can point into the fold on the opposite bank.
#[derive(Default)]
pub(super) struct Lids {
    cells: HashMap<[i32; 2], Vec<[Point; 3]>>,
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
                lids.insert(indices.map(|i| skin[i as usize]));
            }
        }
        lids
    }

    fn insert(&mut self, tri: [Point; 3]) {
        let [a, b, c] = tri.map(cell);
        for x in a[0].min(b[0]).min(c[0])..=a[0].max(b[0]).max(c[0]) {
            for z in a[1].min(b[1]).min(c[1])..=a[1].max(b[1]).max(c[1]) {
                self.cells.entry([x, z]).or_default().push(tri);
            }
        }
    }

    pub(super) fn front(&self, p: Point) -> Option<f64> {
        let det = |u: Point, v: Point| u[0] * v[2] - u[2] * v[0];
        self.cells
            .get(&cell(p))?
            .iter()
            .filter_map(|&[a, b, c]| {
                let (u, v, d) = (sub(b, a), sub(c, a), sub(p, a));
                let area = det(u, v);
                if area == 0. {
                    return None;
                }
                let (s, t) = (det(d, v) / area, det(u, d) / area);
                (s >= 0. && t >= 0. && s + t <= 1.).then_some(a[1] + s * u[1] + t * v[1])
            })
            .min_by(f64::total_cmp)
    }
}

impl Groomer<'_> {
    pub(super) fn lashes(&mut self, film: &Part, at: &[Point], upper: bool) {
        // tools/sculpt/ocular.py sweeps ten points at each of sixty
        // stations. The two margins and the two sides have separate seeds.
        const RING: usize = 10;
        const ROWS: usize = 6;
        let (rings, tail) = at.as_chunks::<RING>();
        debug_assert!(tail.is_empty());
        debug_assert_eq!(rings.len(), 60);
        let centre: Vec<_> = rings
            .iter()
            .map(|row| mul(row.iter().copied().fold([0.; 3], add), 1. / RING as f64))
            .collect();
        let side = film.rest_mm[0][0].signum();
        let up = if upper { 1. } else { -1. };
        let count = if upper { 118 } else { 64 };
        let seed = 0x1A5 ^ (u64::from(upper) << 20) ^ (u64::from(side < 0.) << 26);
        for i in 0..count {
            let mut dice = Dice::new(seed ^ (i as u64) << 3);
            let u = (f64::from(i) + 0.5 + 0.43 * dice.swing()) / f64::from(count);
            let t = (0.055 + 0.92 * u) * (centre.len() - 1) as f64;
            let j = t.floor() as usize;
            let mut root = mix(centre[j], centre[j + 1], t.fract());
            let offset = if upper { 0.79 } else { 0.73 };
            let out = up * (offset + 0.23 * dice.swing());
            root[2] += self.scale * out;
            let mut rest = film.rest_mm[(t.round() as usize) * RING];
            rest[2] += out;
            let Some(y) = self.lids.front(root) else {
                continue;
            };
            root[1] = y + 0.11 * self.scale;

            // Neighboring hairs share some of their fan direction. The
            // lengths peak before the temporal corner and taper into it.
            let groups = if upper { 18. } else { 12. };
            let phase = TAU * (groups * u + 0.61 * (19. * u).sin()) + side;
            let group = phase.sin();
            // Long arcs share a flex and rake. A few fine new hairs break
            // the edge between these tufts without changing root order.
            let young = dice.next() < if upper { 0.15 } else { 0.22 };
            let span = if upper {
                3.8 + 3.95 * smooth(u, 0.04, 0.68)
            } else {
                2.3 + 1.53 * smooth(u, 0.04, 0.72)
            } * dice.between(0.78, 1.13)
                * (1. - 0.08 * phase.cos())
                * if young { 0.64 } else { 1. }
                * (1. - 0.23 * smooth(u, 0.77, 1.))
                * self.scale;
            let fan = side * (1.09 * (u - 0.36) + 0.092 * dice.swing() - 0.099 * group);
            let slope = if upper { -0.16 } else { -0.26 } + 0.111 * dice.swing() - 0.04 * group;
            let curl = if upper { 0.63 } else { -0.22 } + 0.098 * dice.swing() + 0.05 * phase.cos();
            let first = mul(unit([fan, -1., slope]), span);
            let mut path = [root; ROWS];
            let mut previous = root[1];
            for (k, p) in path.iter_mut().enumerate().skip(1) {
                let s = k as f64 / (ROWS - 1) as f64;
                *p = add(root, mul(first, s));
                p[2] += curl * span * s * s * (0.78 + 0.22 * s);
                p[0] += side * group * span * s * s * 0.052;
                if let Some(front) = self.lids.front(*p) {
                    p[1] = p[1].min(front - 0.32 * self.scale);
                }
                p[1] = p[1].min(previous - 0.22 * self.scale);
                previous = p[1];
            }
            // A radial scalp normal can line up with a lash and reverse
            // its ribbon. Use a stable direction across the lid instead.
            let facing = [0.64 * dice.swing(), -0.28, -up];
            let width = if upper { 0.154 } else { 0.096 } * if young { 0.76 } else { 1. };
            // Lashes look darker than the hair on the head and turn grey much later. How much
            // darker is an estimate.
            let colour = mul(self.growth.colour, dice.between(0.13, 0.27));
            let look = Look {
                width: width * dice.between(0.85, 1.11) * self.scale,
                taper: 0.11,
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
            self.out.rooted(first, rest, root, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_forward_roll_shields_the_deeper_fold() {
        let mut lids = Lids::default();
        lids.insert([[-3., 1., -1.], [3., 1., -1.], [0., 1., 4.]]);
        lids.insert([[0., -3., 4.], [3., -2., -1.], [-3., -2., -1.]]);
        lids.insert([[0., -8., 0.], [0., -9., 0.], [0., -10., 2.]]);
        assert_eq!(lids.front([0., 5., 1.5]), Some(-2.5));
        assert_eq!(lids.front([-3., 0., -1.]), Some(-2.));
        assert_eq!(lids.front([-2., 0., 3.]), None);
        assert_eq!(lids.front([9., 0., 0.]), None);
    }
}
