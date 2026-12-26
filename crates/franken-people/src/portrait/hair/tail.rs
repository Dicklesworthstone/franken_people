//! Loose lengths tied at a band. The six motion links carry the whole
//! tail. Its cross sections are drawn in the plane normal to that curve.
use std::collections::BTreeMap;

use super::{
    Chain, Dice, Groomer, Lay, Look, Point, TAU, add, bell, cross, dist, dot, lock_centre,
    lock_dice, mix, mul, smooth, sub, unit,
};

const STRANDS: usize = 2600;
const ROWS: usize = 57;
const LINKS: usize = 6;
const LENGTH_MM: f64 = 225.;
/// Longest strand as a share of the nominal length.
const LONGEST: f64 = 1.04;

/// Rest millimetres from the band. Let the tail fall away from the
/// skull before giving the hanging part a slight lateral bend.
fn suspension(s: f64) -> Point {
    let fall = s * LENGTH_MM;
    let away = 34. * (1. - (-fall / 26.).exp());
    [
        3. * (TAU * 0.8 * s).sin(),
        away - 0.05 * fall,
        -(fall - 0.72 * away).max(-2.) + 4. * bell(fall, 14., 12.),
    ]
}

/// Let the hair wave across the hanging links. Baking those waves into
/// the six spring directions would pull the last link away from vertical.
fn centreline(s: f64) -> Point {
    let mut p = suspension(s);
    let free = smooth(s * LENGTH_MM, 4., 115.);
    p[0] += 4. * free * (TAU * (1.26 * s + 0.07)).sin();
    p[1] += 4.8 * free * (TAU * (0.96 * s + 0.11)).sin();
    p
}

/// A strand's position in the band and its bends relative to the rest curve.
/// The lock and the individual strand have separate repeatable streams.
struct TailStrand {
    root: Point,
    centre: Point,
    length: f64,
    phase: f64,
    drift: f64,
    turns: f64,
    amplitude: f64,
    bend: f64,
    bends: f64,
    wave: f64,
    waves: f64,
    spread: f64,
    tilt: f64,
    ripples: f64,
    lay: Lay,
}

impl TailStrand {
    fn new(dice: &mut Dice) -> Self {
        let turn = TAU * dice.next();
        let off = dice.next().sqrt();
        // Unit disk across the band. Keep neighbours together as the
        // cross section opens, without collapsing them to a single guide.
        let root = [off * turn.cos(), off * turn.sin(), 0.];
        let centre = lock_centre(root, 0.24, 0x7A17);
        let mut lock = lock_dice(centre, 0x7A17);
        // Fewer tips in each successive layer. The inner lengths run
        // furthest while the outer ones break away a little earlier.
        let length = LONGEST - 0.235 * (1. - dice.next()).sqrt() - 0.084 * off * off * lock.next();
        let twist = 1.2 * dice.swing();
        let phase = TAU * lock.next();
        let drift = lock.swing();
        let turns = lock.between(2.1, 4.);
        let amplitude = lock.between(0.78, 1.30);
        let wave = TAU * dice.next();
        let waves = dice.between(5.3, 7.7);
        let stray = dice.next() < 0.043;
        let spread = dice.between(0.31, 1.25) + if stray { 1.52 } else { 0. };
        let width = dice.between(0.27, 0.46) * if stray { 0.61 } else { 1. };
        Self {
            root,
            centre,
            length,
            phase,
            drift,
            turns,
            amplitude,
            bend: TAU * lock.next(),
            bends: 10.4 * lock.between(0.82, 1.18),
            wave,
            waves,
            spread,
            tilt: TAU * dice.next(),
            ripples: dice.between(8.5, 11.8),
            lay: Lay {
                width,
                profile: super::WidthProfile::Full,
                twist,
                depth: 0.35 + 0.65 * off,
                light: lock.between(0.84, 1.14),
            },
        }
    }

    /// The lattice point assigns a lock and seeds its wave. Near the
    /// rim it can lie outside the band. Draw each lock towards the
    /// mean of its actual roots, in the original strand order.
    fn bundle() -> Vec<(Self, Dice)> {
        let mut totals = BTreeMap::new();
        let mut strands = Vec::with_capacity(STRANDS);
        for i in 0..STRANDS {
            let mut dice = Dice::new(0x7A11 ^ ((i as u64) << 4));
            let strand = Self::new(&mut dice);
            let (sum, count) = totals
                .entry(strand.centre.map(f64::to_bits))
                .or_insert(([0.; 3], 0_u32));
            *sum = add(*sum, strand.root);
            *count += 1;
            strands.push((strand, dice));
        }
        for (strand, _) in &mut strands {
            let (sum, count) = totals[&strand.centre.map(f64::to_bits)];
            strand.centre = sum.map(|x| x / f64::from(count));
        }
        strands
    }

    /// A lock opens as it leaves the band. Let individual strands lead
    /// or lag its finer bend until the tips begin to fan out. Reuse the
    /// strand's ripple phase so the band and the cut keep their shape.
    fn bend_lag(&self, s: f64) -> f64 {
        let open = smooth(s, 0.22, 0.48) * (1. - smooth(s, 0.48, 0.63));
        0.8 * open * self.tilt.sin()
    }

    /// Coordinates in the section, in rest mm. Each lock has a slow
    /// sweep and a finer bend. Loose fibres depart from it gradually.
    fn section(&self, s: f64) -> [f64; 2] {
        let release = smooth(s, 0., 0.22);
        let free = release * (1. + 0.50 * smooth(s, 0.63, 0.98));
        let full = 5.5 + 12.6 * smooth(s, 0., 0.30) - 10.2 * smooth(s, 0.45, 1.05);
        let [x, y, _] = mix(self.root, self.centre, 0.50 * release);
        // The band holds the section at s = 0. Give the loose bundle
        // a common turn of about a sixth of a revolution by the tips.
        let spin = release * (0.41 * (4.2 * s).sin() + 0.39 * self.drift * s) - 1.2 * s;
        let (sin, cos) = spin.sin_cos();
        let sweep = TAU * self.turns * s + self.phase;
        let bend = TAU * self.bends * s + self.bend - self.bend_lag(s);
        let gather = 1.4 * smooth(s, 0., 0.13);
        let wave = TAU * self.waves * s + self.wave;
        let spread = 0.9 * free * self.spread;
        let ripple = TAU * self.ripples * s + self.tilt;
        let fine = 0.26 * smooth(s, 0., 0.12) * (0.6 + 0.55 * self.spread);
        [
            (cos * x - sin * y) * full
                + free * self.amplitude * 2.4 * sweep.sin()
                + spread * wave.cos()
                + gather * bend.sin()
                + fine * ripple.sin(),
            (sin * x + cos * y) * 0.80 * full
                + free * self.amplitude * 2.0 * (0.91 * sweep).cos()
                + spread * 0.85 * (1.06 * wave).sin()
                + gather * (bend + self.drift * 0.45).cos()
                + fine * (0.88 * ripple + self.wave).cos(),
        ]
    }

    fn offset(&self, s: f64) -> Point {
        let ahead = unit(sub(centreline(s + 0.01), centreline((s - 0.01).max(0.))));
        let side = unit(cross(ahead, cross([1., 0., 0.], ahead)));
        let [x, y] = self.section(s);
        add(mul(side, x), mul(cross(side, ahead), y))
    }
}

/// Keep the two edges on their own sides of the strand. The offset points
/// away from the centre of the lock, so it can turn almost halfway round in
/// one step when a strand passes close to the axis. Project the preceding
/// direction into the new section and choose the nearer face of the ribbon.
fn follow_section(path: &[Point; ROWS], facing: &mut [Point; ROWS]) {
    let mut previous = [0.; 3];
    for (k, face) in facing.iter_mut().enumerate() {
        let along = unit(sub(path[(k + 1).min(ROWS - 1)], path[k.saturating_sub(1)]));
        let project = |p| unit(sub(p, mul(along, dot(p, along))));
        let carried = project(previous);
        let radial = project(*face);
        let alignment = dot(carried, radial);
        let near = if alignment < 0. {
            mul(radial, -1.)
        } else {
            radial
        };
        // Follow the radius exactly through turns up to 60 degrees. As the
        // two directions approach a right angle, bisect them to leave room
        // for the strand's own twist and the bend of the next section.
        let share = (1. - 2. * alignment.abs()).max(0.);
        *face = unit(add(near, mul(carried, share)));
        previous = *face;
    }
}

/// Measure the spread about each straight link from both edges of the
/// actual ribbons. Reserve room at both ends for the widest section
/// in between. Include waves, strays and the lift over the fitted skin.
fn radii(at: &[Point], step: f64, points: &[Point], loose: &[[f64; 2]]) -> [f64; LINKS + 1] {
    let mut spread = [0_f64; LINKS + 1];
    for (&p, &[run, _]) in points.iter().zip(loose) {
        let t = run / step;
        let i = (t as usize).min(LINKS - 1);
        let axis = mix(at[i], at[i + 1], t - i as f64);
        let r = dist(p, axis);
        spread[i] = spread[i].max(r);
        spread[i + 1] = spread[i + 1].max(r);
    }
    spread
}

impl Groomer<'_> {
    pub(super) fn tail(&mut self, tie: Point, bind: usize) -> Chain {
        let scale = self.scale;
        let len = LENGTH_MM * scale;
        let axis = |s: f64| add(tie, mul(centreline(s), scale));
        let first = self.out.at.len();
        for (strand, mut dice) in TailStrand::bundle() {
            let mut path = [[0.; 3]; ROWS];
            let mut facing = [[0.; 3]; ROWS];
            for k in 0..ROWS {
                let s = k as f64 / (ROWS - 1) as f64 * strand.length;
                let offset = strand.offset(s);
                facing[k] = unit(offset);
                path[k] = self
                    .shell
                    .lift(add(axis(s), mul(offset, scale)), 2. * scale);
            }
            follow_section(&path, &mut facing);
            self.emit_facing(bind, &path, &facing, &mut dice, strand.lay, None);
            self.out.hang(ROWS, |k, _| {
                [k as f64 / (ROWS - 1) as f64 * strand.length * len, 1.]
            });
        }
        let at: Vec<Point> = (0..=LINKS)
            .map(|k| {
                add(
                    tie,
                    mul(suspension(LONGEST * k as f64 / LINKS as f64), scale),
                )
            })
            .collect();
        let step = LONGEST * len / LINKS as f64;
        let spread = radii(&at, step, &self.out.at[first..], &self.out.loose[first..]);
        // Preserve the rest shape where the tail emerges from the band.
        let clear = at
            .iter()
            .zip(spread)
            .map(|(&p, radius)| (self.shell.gap(p) - 0.3).min(radius))
            .collect();

        // The band itself.
        let ring: Vec<Point> = (0..=36)
            .map(|k| {
                let a = TAU * f64::from(k) / 36.;
                add(tie, mul([a.cos(), 0.35, a.sin()], 7.4 * self.scale))
            })
            .collect();
        let dark = [0.012, 0.012, 0.014];
        let look = Look {
            width: 4.2 * self.scale,
            taper: 1.,
            root: dark,
            tip: dark,
            twist: 0.,
        };
        let (j, w) = self.bind(bind);
        let j = j.to_vec();
        self.out.push(&ring, |_, p| sub(p, tie), &look, (&j, w));
        Chain {
            at,
            step,
            clear,
            stiff: 5.,
            damping: 0.22,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strand_passing_through_the_axis_keeps_its_edges() {
        let path = std::array::from_fn(|i| [0., 0., -(i as f64)]);
        let mut facing = std::array::from_fn(|i| [10. - i as f64, 0., 0.]);
        follow_section(&path, &mut facing);
        assert_eq!(facing, [[1., 0., 0.]; ROWS]);
    }

    #[test]
    fn the_edges_of_a_tail_ribbon_stay_in_order_across_each_bend() {
        for (strand, _) in TailStrand::bundle() {
            let mut facing = [[0.; 3]; ROWS];
            let path = std::array::from_fn(|k| {
                let s = k as f64 / (ROWS - 1) as f64 * strand.length;
                let offset = strand.offset(s);
                facing[k] = unit(offset);
                add(centreline(s), offset)
            });
            follow_section(&path, &mut facing);
            let mut strip = super::super::Ribbons::default();
            let look = Look {
                width: strand.lay.width,
                taper: 0.11,
                root: [0.; 3],
                tip: [0.; 3],
                twist: strand.lay.twist,
            };
            strip.push(&path, |k, _| facing[k], &look, (&[0; 4], [1., 0., 0., 0.]));
            assert_eq!(strip.at.len(), 2 * ROWS);
            for (segment, pair) in path.windows(2).zip(strip.at.windows(4).step_by(2)) {
                let along = sub(segment[1], segment[0]);
                let a = sub(pair[1], pair[0]);
                let b = sub(pair[3], pair[2]);
                assert!(dot(a, b) > 0.);
                assert!(dot(cross(along, a), cross(along, b)) > 0.);
            }
        }
    }

    #[test]
    fn a_wide_section_needs_space_at_both_ends_of_its_link() {
        let axis: Vec<_> = (0..=LINKS).map(|i| [2., 0., -10. * i as f64]).collect();
        let points = [
            [2., 3., -13.],
            [5., 4., -19.],
            [2., 1., -20.],
            [2., 6., -60.],
        ];
        let loose = [13., 19., 20., 60.].map(|run| [run, 1.]);
        assert_eq!(
            radii(&axis, 10., &points, &loose),
            [0., 5., 5., 1., 0., 6., 6.]
        );
    }

    #[test]
    fn each_lock_gathers_at_its_own_roots_inside_the_band() {
        let strands = TailStrand::bundle();
        assert_eq!(strands.len(), 2600);
        let mut locks: BTreeMap<_, Vec<_>> = BTreeMap::new();
        let mut outside = false;
        for (i, (strand, dice)) in strands.iter().enumerate() {
            let mut original = Dice::new(0x7A11 ^ ((i as u64) << 4));
            let raw = TailStrand::new(&mut original);
            assert_eq!(strand.root, raw.root);
            assert_eq!(strand.length, raw.length);
            assert_eq!(strand.lay.width, raw.lay.width);
            assert_eq!(dice.0, original.0);
            outside |= raw.centre[0].hypot(raw.centre[1]) > 1.;
            locks
                .entry(raw.centre.map(f64::to_bits))
                .or_default()
                .push(strand);
        }
        assert!(outside && locks.len() > 1);
        for lock in locks.values() {
            let centre = lock[0].centre;
            assert!(centre[0].hypot(centre[1]) <= 1.);
            let mut residual = [0.; 3];
            for strand in lock {
                assert_eq!(strand.centre, centre);
                residual = add(residual, sub(strand.root, centre));
            }
            assert!(dist(residual, [0.; 3]) < 1e-12);
        }
    }

    #[test]
    fn strands_lead_and_lag_only_in_the_opening_part_of_the_lock() {
        let mut leads = false;
        let mut lags = false;
        for (strand, _) in TailStrand::bundle() {
            assert!(strand.length > 0.63);
            for s in [0., 0.22, 0.63, strand.length] {
                assert_eq!(strand.bend_lag(s), 0.);
            }
            let peak = strand.bend_lag(0.48);
            assert!(peak.abs() <= 0.8);
            leads |= peak < 0.;
            lags |= peak > 0.;
            for s in [0.35, 0.555] {
                assert!((strand.bend_lag(s) - 0.5 * peak).abs() < 1e-12);
            }
        }
        assert!(leads && lags);
    }

    #[test]
    fn the_band_keeps_its_radius_as_the_tail_opens_and_feathers() {
        let mut ends = Vec::new();
        let mut widths = Vec::new();
        for (i, (hair, _)) in TailStrand::bundle().into_iter().enumerate() {
            let [x, y] = hair.section(0.);
            assert!(x.hypot(y) <= 5.5);
            assert!((x - 5.5 * hair.root[0]).abs() < 1e-12);
            assert!((y - 4.4 * hair.root[1]).abs() < 1e-12);
            assert!(hair.length > 0. && hair.length <= LONGEST);
            widths.push(hair.lay.width);
            let mut last = add(centreline(0.), hair.offset(0.));
            for k in 1..ROWS {
                let s = k as f64 / (ROWS - 1) as f64 * hair.length;
                let here = add(centreline(s), hair.offset(s));
                let step_mm = dist(here, last);
                assert!(
                    step_mm > 0. && step_mm < 10.,
                    "strand {i}, step {k}: {step_mm} mm"
                );
                last = here;
            }
            ends.push(last[2]);
        }
        // A straight cut with uniformly distributed lengths has roughly
        // as many tips at the lowest end as in the middle of the spread.
        ends.sort_by(f64::total_cmp);
        let mid = ends[ends.len() / 2];
        let count = |z: f64| ends.iter().filter(|&&v| v >= z && v < z + 1.).count();
        assert!(count(ends[0]) < count(mid));
        assert!(widths.iter().any(|&x| x < 0.27));
        assert!(widths.iter().any(|&x| x > 0.27));
    }
}
