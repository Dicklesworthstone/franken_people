//! Distribute extra rows where a lock can be seen, including the underside
//! by the jaw. Carry a bend a little way into the inner layers too.
use super::{BobWave, Point, Shell, TAU, add, cross, length, mix, mul, smooth, sub, unit};
use std::f64::consts::FRAC_1_SQRT_2;

const LAYER_START_MM: f64 = 32.;

/// Count the exposed samples on each successive segment. Trace both sides
/// along the three body axes and both horizontal diagonals. The camera and
/// the order of the strands do not affect the outermost depth in a cell.
pub(super) fn exposure<'a>(
    shell: &Shell,
    paths: impl Iterator<Item = &'a [Point]> + Clone,
) -> Vec<u8> {
    const CELL_MM: f64 = 2.;
    const SAMPLES: usize = 7;
    let local = |p| mul(sub(p, shell.centre), 1. / shell.scale);
    let radius = paths
        .clone()
        .flatten()
        .map(|&p| length(local(p)))
        .fold(0., f64::max);
    let half = (radius / CELL_MM).ceil() + 1.;
    let side = 2 * half as usize;
    let bin = |u: f64| ((u / CELL_MM).floor() + half) as usize;
    let segments = paths.flat_map(|path| path.windows(2));
    let mut flags = vec![0u8; segments.clone().count()];
    let empty = [f64::INFINITY, f64::NEG_INFINITY];
    let mut limits = vec![empty; side * side];
    for axis in 0..5 {
        limits.fill(empty);
        let project = |[x, y, z]: Point| match axis {
            0 => [x, y, z],
            1 => [y, -x, z],
            2 => [z, y, x],
            3 => [(x + y) * FRAC_1_SQRT_2, (y - x) * FRAC_1_SQRT_2, z],
            _ => [(x - y) * FRAC_1_SQRT_2, (y + x) * FRAC_1_SQRT_2, z],
        };
        let samples = |pair: &[Point]| {
            let a = project(local(pair[0]));
            let b = project(local(pair[1]));
            (0..SAMPLES).map(move |i| {
                let t = (i as f64 + 0.5) / SAMPLES as f64;
                let [depth, x, y] = mix(a, b, t);
                (bin(x) * side + bin(y), depth)
            })
        };
        for pair in segments.clone() {
            for (cell, d) in samples(pair) {
                let [lo, hi] = &mut limits[cell];
                *lo = lo.min(d);
                *hi = hi.max(d);
            }
        }
        for (mask, pair) in flags.iter_mut().zip(segments.clone()) {
            for (i, (cell, d)) in samples(pair).enumerate() {
                let [lo, hi] = limits[cell];
                if (d - lo).min(hi - d) < 0.8 {
                    *mask |= 1 << i;
                }
            }
        }
    }
    for mask in &mut flags {
        *mask = mask.count_ones() as u8;
    }
    flags
}

/// Positions in units of the original guide step. Additional rows must
/// not change where the strand tapers, twists, or starts to swing.
pub(super) struct Rows {
    pub(super) points: Vec<Point>,
    pub(super) positions: Vec<f64>,
}

impl BobWave {
    /// Cut in layers at the jaw. Let the ends of a lock swing to the
    /// same side, varying their lengths a little from strand to strand.
    /// The short back of the cut already follows the nape.
    pub(super) fn layer(&self, path: &mut [Point], shell: &Shell) {
        let last = (path.len() - 1) as f64;
        let trim = 21. * (0.48 + 0.36 * self.phase.cos() + 0.19 * self.detail.sin());
        for (i, p) in path.iter_mut().enumerate().skip(1) {
            let [_, y, z] = mul(sub(*p, shell.centre), 1. / shell.scale);
            let low = smooth(-z, LAYER_START_MM, 110.);
            if low == 0. {
                continue;
            }
            let s = i as f64 / last;
            let side = unit(cross(shell.out(*p), [0., 0., -1.]));
            let drift = 3.5 * smooth(s, 0., 0.36) * (self.phase - 0.055 * z).sin();
            let lift = trim * (0.28 + 0.72 * smooth(y, 85., -40.)) * smooth(s, 0.45, 1.);
            let shift = add(mul(side, drift), [0., 0., lift]);
            *p = shell.lift(add(*p, mul(shift, low * shell.scale)), 0.6 * shell.scale);
        }
    }

    // The outer steps have at most four subdivisions. Limit the
    // spread in pitch so the tightest curls turn less between rows.
    fn ripple_mm(&self) -> f64 {
        15. + 1.2 * (self.phase + self.detail).sin()
    }

    fn divisions(&self, exposed: u8) -> usize {
        match exposed {
            7 => 4,
            5..=6 => 3,
            _ if exposed >= 3 || self.stray => 2,
            _ => 1,
        }
    }

    /// A cubic has the same tangent on both sides of each control.
    /// The centreline carries a shared, slow wave and a finer curl
    /// particular to this hair. Soften the curl across the crown.
    pub(super) fn refine(
        &self,
        path: &[Point],
        shell: &Shell,
        step: f64,
        exposure: &[u8],
        twist: f64,
    ) -> Rows {
        let last = path.len() - 1;
        debug_assert_eq!(last, exposure.len());
        // Taper and separation expose some of a lock before its guide
        // reaches the outer layer. Start curving the preceding long step,
        // or two steps when most of that outer segment is exposed.
        let steps = |i: usize| {
            let n = self.divisions(exposure[i]);
            if n == 1
                && path[i][2] < shell.centre[2] - LAYER_START_MM * shell.scale
                && (exposure.get(i + 1).is_some_and(|&k| k >= 3)
                    || exposure.get(i + 2).is_some_and(|&k| k >= 5))
                && length(sub(path[i + 1], path[i])) > 10. * shell.scale
            {
                2
            } else {
                n
            }
        };
        let count = 1 + (0..last).map(steps).sum::<usize>();
        let ripple_mm = self.ripple_mm();
        // Carry the lock's slow wave through every strand. Wind the
        // finer curl against the strand's own roll, so adjacent hairs
        // need not all turn in the same direction.
        let turn = if twist > 0. { -1. } else { 1. };
        let mut points = Vec::with_capacity(count);
        let mut positions = Vec::with_capacity(count);
        points.push(path[0]);
        positions.push(0.);
        for i in 0..last {
            let divisions = steps(i);
            let a = path[i];
            let b = path[i + 1];
            if divisions == 1 && (i + 1 == last || steps(i + 1) == 1) {
                points.push(b);
                positions.push((i + 1) as f64);
                continue;
            }
            let left = mul(sub(b, path[i.saturating_sub(1)]), 0.5);
            let right = mul(sub(path[(i + 2).min(last)], a), 0.5);
            for j in 1..=divisions {
                let t = j as f64 / divisions as f64;
                let p = add(
                    mix(a, b, smooth(t, 0., 1.)),
                    mul(sub(mul(left, 1. - t), mul(right, t)), t * (1. - t)),
                );
                let u = i as f64 + t;
                let mm = u * step / shell.scale;
                let out = shell.out(p);
                let across = unit(cross(out, mix(left, right, t)));
                let crown = smooth(out[2], 0.28, 0.85);
                let amount =
                    self.amplitude_mm * smooth(mm, 0., 12.) * shell.scale * (1. - 0.14 * crown);
                let arc = TAU * mm / self.period_mm + self.phase;
                let fine = TAU * mm / ripple_mm + self.detail;
                let ripple = if divisions == 2 { 0.36 } else { 0.72 } * (1. - 0.36 * crown);
                let lift = amount * (arc.sin() + ripple * fine.cos() + 0.1);
                let drift = amount * (0.83 * arc.cos() + turn * ripple * fine.sin());
                let shifted = add(p, add(mul(out, lift), mul(across, drift)));
                points.push(shell.lift(shifted, 0.6 * shell.scale));
                positions.push(u);
            }
        }
        Rows { points, positions }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Dice;
    use super::*;
    use crate::math::dist;

    #[test]
    fn only_count_a_sample_once_even_on_two_exposed_sides() {
        let shell = Shell::new([0.; 3], 1., &[]);
        let middle = [[1., 0.25, 0.1], [1.2, 0.4, 0.5]];
        let mut guides = vec![middle];
        assert_eq!(exposure(&shell, guides.iter().map(|a| &a[..])), [7]);
        for shift in [
            [6., 0., 0.],
            [0., 6., 0.],
            [0., 0., 6.],
            [5., 5., 0.],
            [5., -5., 0.],
        ] {
            for sign in [1., -1.] {
                guides.push(middle.map(|p| add(p, mul(shift, sign))));
            }
        }
        let cover = exposure(&shell, guides.iter().map(|p| &p[..]));
        assert_eq!(cover[0], 0);
        assert!(cover[1..].iter().all(|&x| x == 7));
        let reverse = exposure(&shell, guides.iter().rev().map(|p| &p[..]));
        assert!(cover.iter().eq(reverse.iter().rev()));
    }

    #[test]
    fn layering_leaves_the_crown_and_root_while_parting_the_ends() {
        let shell = Shell::new([0.; 3], 1., &[]);
        let guide = [
            [90., -40., 18.],
            [90., -40., -26.],
            [90., -40., -72.],
            [90., -40., -112.],
        ];
        let mut a = guide;
        let mut b = guide;
        let mut wave = BobWave::new(0.5, false, &mut Dice::new(3), &mut Dice::new(7));
        wave.detail = 0.25 * TAU;
        wave.layer(&mut a, &shell);
        wave.detail = 0.75 * TAU;
        wave.layer(&mut b, &shell);
        assert_eq!(a[..2], guide[..2]);
        assert_eq!(b[..2], guide[..2]);
        assert_eq!(a[3][..2], b[3][..2]);
        assert!((a[3][2] - b[3][2] - 2. * 21. * 0.19).abs() < 1e-10);
        assert!(a.windows(2).all(|s| s[0][2] > s[1][2]));
    }

    #[test]
    fn fine_pitch_varies_within_a_lock_and_stays_in_range() {
        let mut wave = BobWave::new(0.5, false, &mut Dice::new(3), &mut Dice::new(7));
        wave.phase = TAU / 4.;
        for (detail, mm) in [(0., 16.2), (TAU / 4., 15.), (TAU / 2., 13.8)] {
            wave.detail = detail;
            assert!((wave.ripple_mm() - mm).abs() < 1e-12);
        }
    }

    #[test]
    fn a_long_step_can_show_before_the_rest_of_a_layer() {
        let wave = BobWave::new(0.5, false, &mut Dice::new(3), &mut Dice::new(7));
        for scale in [0.5, 1., 1.5] {
            let origin = [0., 0., 1700.];
            let shell = Shell::new(origin, scale, &[]);
            let path = [18., 36., 48., 60., 72., 80., 92.]
                .map(|drop| add(origin, mul([90., 0., -drop], scale)));
            let rows = |exposure: [u8; 6]| {
                wave.refine(&path, &shell, 12. * scale, &exposure, -1.05)
                    .positions
            };
            // The first step is above the layers. The fifth is only 8 mm.
            let visible = rows([0, 0, 0, 5, 0, 3]);
            assert!(!rows([0, 3, 0, 0, 0, 0]).contains(&0.5));
            assert!(visible.contains(&1.5) && visible.contains(&2.5));
            assert!(!visible.contains(&4.5));
            let partial = rows([0, 0, 0, 3, 0, 0]);
            assert!(!partial.contains(&1.5) && partial.contains(&2.5));
            assert_eq!(rows([0; 6]), [0., 1., 2., 3., 4., 5., 6.]);
        }
    }

    #[test]
    fn ribbon_roll_changes_the_direction_of_the_fine_curl() {
        let shell = Shell::new([0.; 3], 1., &[]);
        let path = [0., -16., -32., -48.].map(|z| [120., 0., z]);
        let wave = BobWave::new(0.5, false, &mut Dice::new(3), &mut Dice::new(7));
        let a = wave.refine(&path, &shell, 16., &[7; 3], -1.05);
        let b = wave.refine(&path, &shell, 16., &[7; 3], 1.05);
        assert_eq!(a.positions, b.positions);
        assert_eq!(a.points[0], path[0]);
        assert_eq!(b.points[0], path[0]);
        let mut widest: f64 = 0.;
        for (p, q) in a.points.iter().zip(&b.points) {
            // The guide and radial direction lie in the xz plane.
            assert_eq!(p[0], q[0]);
            assert_eq!(p[2], q[2]);
            widest = widest.max((p[1] - q[1]).abs());
        }
        assert!(widest > 0.25);
    }

    #[test]
    fn loose_strands_keep_the_root_and_curve_between_guides() {
        let shell = Shell::new([0.; 3], 1., &[]);
        let guide = [
            [90., 0., -12.],
            [90., 0., -30.],
            [90., 0., -48.],
            [90., 0., -66.],
        ];
        let mut group = Dice::new(12);
        let mut own = Dice::new(31);
        let inner = BobWave::new(0.1, false, &mut group, &mut own);
        let hidden = inner.refine(&guide, &shell, 18., &[0; 3], -1.05);
        assert_eq!(hidden.points, guide);
        let mixed = inner.refine(&guide, &shell, 18., &[0, 7, 3], -1.05);
        assert_eq!(mixed.positions, [0., 1., 1.25, 1.5, 1.75, 2., 2.5, 3.]);
        assert_eq!(mixed.points[0], guide[0]);
        let loose = BobWave::new(0.1, true, &mut group, &mut own);
        let rows = loose.refine(&guide, &shell, 18., &[0, 5, 7], -1.05);
        assert_eq!(rows.positions.len(), 1 + 2 + 3 + 4);
        assert_eq!(rows.points[0], guide[0]);
        assert_eq!(rows.points.len(), rows.positions.len());
        assert!(rows.points[2..].windows(2).all(|p| dist(p[0], p[1]) < 10.));
        assert!(rows.points.iter().any(|p| (p[0] - guide[0][0]).abs() > 1.));
    }
}
