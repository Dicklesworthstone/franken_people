//! Skin that slides over the face. An action is a few pulls, each with a place, a direction and
//! a reach. Depth follows a smoothed base, so the brow keeps its shape as it rises over the
//! forehead. Where the pulls push skin together it bulges, and drawn lines deepen into furrows.
use super::{Kind, lids};
use crate::{
    Point,
    shape::{bump, smooth},
};

/// Pulls near the middle fade out this far across it.
pub(super) const ACROSS: f64 = 6.;

pub(super) struct Pull {
    at: [f64; 2],
    /// Reach towards the middle, towards the temple, down and up.
    reach: [f64; 4],
    pub(super) by: [f64; 2],
}

pub(super) const fn pull(at: [f64; 2], reach: [f64; 4], by: [f64; 2]) -> Pull {
    Pull { at, reach, by }
}

/// On the left half, as distance from the middle and height, in millimetres.
fn pulls(kind: Kind) -> &'static [Pull] {
    match kind {
        Kind::BrowIn => &const { [pull([15., 1703.], [17., 17., 9., 30.], [-0.4, 7.2])] },
        Kind::BrowOut => &const { [pull([43., 1701.], [18., 20., 9., 32.], [0.3, 6.5])] },
        Kind::BrowLow => {
            &const {
                [
                    pull([18., 1702.], [15., 17., 9., 14.], [-3.2, -4.4]),
                    pull([40., 1701.], [14., 14., 8., 17.], [-1.2, -1.9]),
                ]
            }
        }
        Kind::Cheek => {
            &const {
                [
                    pull([39., 1660.], [18., 20., 24., 15.], [-0.8, 6.6]),
                    pull([60., 1685.], [15., 13., 15., 13.], [-1.7, 0.5]),
                    pull([46., 1701.], [13., 14., 8., 14.], [-0.3, -1.2]),
                ]
            }
        }
        Kind::Nose => {
            &const {
                [
                    pull([15., 1648.], [8., 9., 17., 15.], [0.6, 4.4]),
                    pull([11., 1672.], [9., 10., 14., 12.], [0., 3.]),
                    pull([15., 1701.], [13., 12., 9., 14.], [-1.4, -2.2]),
                ]
            }
        }
        _ => &[],
    }
}

/// A bell that ends, so that an action leaves the rest of the face exactly alone.
pub(super) fn reach(p: &Pull, x: f64, z: f64) -> f64 {
    let [inward, outward, down, up] = p.reach;
    let (dx, dz) = (x - p.at[0], z - p.at[1]);
    let a = dx / if dx < 0. { inward } else { outward };
    let b = dz / if dz < 0. { down } else { up };
    let bell = (-(a * a + b * b)).exp();
    bell * smooth(bell, 0.004, 0.04)
}

pub(super) fn raises_brow(kind: Kind) -> bool {
    matches!(kind, Kind::BrowIn | Kind::BrowOut)
}

/// How far the skin at one point of the left half goes sideways and up.
pub(super) fn slide(kind: Kind, side: f64, at: f64, q: Point) -> [f64; 2] {
    let [x, _, z] = q;
    let mut d = drawn(kind, side, x, z);
    d[1] += lids::rise(kind, side, at, q);
    d
}

/// Depth below the middle of the brow, as the pull that raises it counts it. The brow is one piece,
/// so the count starts at its lower edge. It then runs fast, for the skin below unfolds within a
/// few millimetres. The root of the nose has no such fold.
fn below_brow(x: f64, d: f64) -> f64 {
    if d <= 0. {
        return d;
    }
    let past = |d: f64| 0.5 * (d - 8. + (d - 8.).hypot(2.5));
    let folded = 2.2 * (past(d) - past(0.));
    d + smooth(x, 3., 17.) * (folded - d)
}

fn drawn(kind: Kind, side: f64, x: f64, z: f64) -> [f64; 2] {
    let mut d = [0.; 2];
    for p in pulls(kind) {
        // The brow is one piece, so all of it rises alike and the skin below it unfolds.
        let z = if raises_brow(kind) {
            p.at[1] - below_brow(x, p.at[1] - z)
        } else {
            z
        };
        let w = reach(p, x, z);
        d[0] += w * p.by[0];
        d[1] += w * p.by[1];
    }
    if d == [0.; 2] {
        return d;
    }
    // Skin near the opening belongs to the lids.
    let near = match kind {
        Kind::Cheek => 11.,
        Kind::BrowLow => 8.5,
        // Pin the outer canthus and distribute the pull all the way up to the
        // lower edge of the brow. A short transition concentrates the strain
        // where the upper lid runs down into the temple.
        Kind::BrowOut => 6. + 7. * smooth(z, 1698., 1690.),
        _ => 6.,
    };
    let keep = smooth(x, -ACROSS, ACROSS) * smooth(lids::clear_of(side, x, z), 0.6, near);
    // Skin on the midline cannot be pulled across by one side alone.
    [d[0] * keep * smooth(x, 0., 13.), d[1] * keep]
}

/// Thickness of the layer that a squeeze pushes out, in millimetres.
fn padding(kind: Kind) -> f64 {
    match kind {
        Kind::Cheek => 5.,
        Kind::Nose => 3.,
        _ => 3.6,
    }
}

/// Extra depth: bulges come forward and furrows go in.
pub(super) fn relief(kind: Kind, side: f64, at: f64, q: Point) -> f64 {
    // Fat spreads a squeeze over a few millimetres.
    const H: f64 = 2.;
    let [x, _, z] = q;
    if pulls(kind).is_empty() {
        return match kind {
            // The lower lid rolls up into a small pad when it tightens.
            Kind::Tight => {
                let (u, v) = (x - lids::EYE[0], z - lids::EYE[2]);
                let low = lids::aperture(u, side)[1];
                -0.55 * bump(v, low - 2.6, 2.) * bump(u, 1., 9.5)
            }
            _ => 0.,
        };
    }
    let a = [drawn(kind, side, x + H, z), drawn(kind, side, x - H, z)];
    let b = [drawn(kind, side, x, z + H), drawn(kind, side, x, z - H)];
    let spread = ((a[0][0] - a[1][0]) + (b[0][1] - b[1][1])) / (2. * H);
    // The plate in the upper lid does not thin when the skin above it is drawn up.
    let soft = if raises_brow(kind) {
        smooth(lids::clear_of(side, x, z), 0.6, 4.)
    } else {
        1.
    };
    // Sampling strain over 4 mm picks up a rising cheek at the outer
    // corner and a lowering brow at the inner one. Even where sliding
    // has stopped this can push the fixed fold through a closing lid.
    let rim = if matches!(kind, Kind::Cheek | Kind::BrowLow) {
        smooth(lids::clear_of(side, x, z), 0.65, 3.8)
    } else {
        1.
    };
    rim * at * (soft * padding(kind) * give(spread) + furrows(kind, side, x, z))
}

/// Skin thins less than it bulges, and neither goes on for ever.
pub(super) fn give(spread: f64) -> f64 {
    let most = if spread < 0. { 0.6 } else { 0.22 };
    most * (spread / most).tanh()
}

/// A furrow with a low rim on both sides, across `d`.
pub(super) fn line(d: f64, wide: f64) -> f64 {
    bump(d, 0., wide) - 0.42 * bump(d, 0., 2.6 * wide)
}

/// Lines that an action deepens. The forehead lines run along those of the resting face.
fn furrows(kind: Kind, side: f64, x: f64, z: f64) -> f64 {
    let across = smooth(x, -ACROSS, ACROSS);
    match kind {
        Kind::BrowIn | Kind::BrowOut => {
            let along = if kind == Kind::BrowIn {
                bump(x, 8., 21.) * across
            } else {
                bump(x, 41., 17.)
            };
            if along < 0.01 {
                return 0.;
            }
            let rows = [(1716.5, 0.55), (1726.5, 0.8), (1737., 0.62)];
            rows.iter()
                .map(|&(h, deep)| {
                    let h = h + 0.9 * (0.132 * x * side).sin() - 0.0018 * x * x + 0.05 * x;
                    deep * line(z - h, 1.45)
                })
                .sum::<f64>()
                * along
        }
        Kind::BrowLow => {
            // Two upright lines between the brows, and a short one across the root of the nose.
            let lean = x - 6.3 - 0.5 * side - 0.2 * (z - 1701.);
            let upright = line(lean, 1.35) * bump(z, 1700.5 + side, 6.2);
            (0.95 + 0.12 * side) * upright * smooth(x, 0.5, 3.)
        }
        Kind::Cheek => {
            // Lines fan out from the outer corner of the eye.
            let (u, v) = (x - lids::EYE[0] - 13., z - lids::EYE[2] - 0.6);
            let out = (u * u + v * v).sqrt();
            let along = smooth(out, 4.5, 8.) * smooth(out, 21., 12.) * smooth(u, 1., 4.);
            let low = lids::aperture(u + 13., side)[1];
            let under = 0.3 * line(v + 0.6 - low + 6.4, 2.2) * bump(u, -11., 11.);
            if along == 0. {
                return under;
            }
            let angle = v.atan2(u);
            let fan = [(0.52, 0.8), (0.08, 1.), (-0.38, 0.85)];
            under
                + 0.75
                    * along
                    * fan
                        .iter()
                        .map(|&(a, deep)| deep * line((angle - a) * out, 1.15))
                        .sum::<f64>()
        }
        Kind::Nose => {
            // Across the root, and slanting down its side.
            let row = |h: f64, wide: f64| line(z - h + 0.035 * x * x, 1.05) * bump(x, 0., wide);
            let root = (row(1692.5, 6.) + 0.8 * row(1687.6, 7.) + 0.5 * row(1683.2, 6.)) * across;
            let slant =
                line(z - 1677. - 0.55 * (x - 11.), 1.3) * bump(x, 11.5, 4.6) * bump(z, 1677., 9.);
            0.6 * root + 0.6 * slant
        }
        _ => 0.,
    }
}

/// Values on a square grid, smoothed and read back without steps.
pub(super) struct Field {
    low: [f64; 2],
    step: f64,
    size: [usize; 2],
    cells: Vec<f64>,
}

impl Field {
    /// Average the samples of each cell and blur the filled ones into the gaps.
    pub(super) fn new(
        low: [f64; 2],
        step: f64,
        size: [usize; 2],
        passes: usize,
        samples: impl Iterator<Item = ([f64; 2], f64)>,
    ) -> Self {
        let mut sum = vec![[0.; 2]; size[0] * size[1]];
        for (p, value) in samples {
            let [i, j] = [0, 1].map(|k| ((p[k] - low[k]) / step).floor());
            if i < 0. || j < 0. || i as usize >= size[0] || j as usize >= size[1] {
                continue;
            }
            let cell = &mut sum[j as usize * size[0] + i as usize];
            *cell = [cell[0] + value, cell[1] + 1.];
        }
        // Every filled cell counts the same, however many samples it holds.
        for c in &mut sum {
            if c[1] > 0. {
                *c = [c[0] / c[1], 1.];
            }
        }
        for _ in 0..passes {
            sum = blurred(&sum, 1, size[0]);
            sum = blurred(&sum, size[0], size[1]);
        }
        let cells = sum
            .iter()
            .map(|c| if c[1] > 1e-12 { c[0] / c[1] } else { 0. })
            .collect();
        Self {
            low,
            step,
            size,
            cells,
        }
    }

    /// A smooth quadratic patch over the nine cells around a place.
    pub(super) fn at(&self, p: [f64; 2]) -> f64 {
        let weights = |t: f64| {
            [
                0.5 * (0.5 - t).powi(2),
                0.75 - t * t,
                0.5 * (0.5 + t).powi(2),
            ]
        };
        let place = |k: usize| {
            let v = (p[k] - self.low[k]) / self.step - 0.5;
            let v = v.clamp(1., self.size[k] as f64 - 2.);
            (v.round() as usize, weights(v - v.round()))
        };
        let ((i, a), (j, b)) = (place(0), place(1));
        let mut sum = 0.;
        for (dj, wb) in b.iter().enumerate() {
            for (di, wa) in a.iter().enumerate() {
                sum += wa * wb * self.cells[(j + dj - 1) * self.size[0] + i + di - 1];
            }
        }
        sum
    }
}

/// Depth of the front of the resting face without its small forms, in 2 mm cells.
pub(super) fn relaxed(points: impl Iterator<Item = Point>, passes: usize) -> Field {
    let front = points.filter_map(|[x, y, z]| {
        let side = if x < 0. { -1. } else { 1. };
        (y < -18. && lids::clear_of(side, x.abs(), z) > 0.8).then_some(([x, z], y))
    });
    Field::new([-90., 1530.], 2., [91, 136], passes, front)
}

/// One pass of a 1-2-1 filter along rows or columns.
fn blurred(cells: &[[f64; 2]], stride: usize, n: usize) -> Vec<[f64; 2]> {
    (0..cells.len())
        .map(|k| {
            let at = (k / stride) % n;
            let before = if at > 0 { cells[k - stride] } else { cells[k] };
            let after = if at + 1 < n {
                cells[k + stride]
            } else {
                cells[k]
            };
            [0, 1].map(|c| 0.25 * before[c] + 0.5 * cells[k][c] + 0.25 * after[c])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lowering_brow_leaves_the_inner_lid_fold_in_place() {
        for side in [-1., 1.] {
            for u in [-14.9, -14.5, -14., -13.5] {
                let [top, bottom] = lids::aperture(u, side);
                let p = [lids::EYE[0] + u, -77., lids::EYE[2] + (top + bottom) / 2.];
                assert_eq!(slide(Kind::BrowLow, side, 1., p), [0.; 2]);
                assert_eq!(relief(Kind::BrowLow, side, 1., p), 0.);
            }
            assert!(slide(Kind::BrowLow, side, 1., [18., -75., 1702.])[1] < -4.);
        }
    }

    #[test]
    fn the_cheek_lifts_the_pad_but_leaves_the_lid_edge_alone() {
        for side in [-1., 1.] {
            for i in -54..=54 {
                let u = f64::from(i) * 0.25;
                for v in lids::aperture(u, side) {
                    let p = [lids::EYE[0] + u, -73., lids::EYE[2] + v];
                    assert_eq!(relief(Kind::Cheek, side, 1., p), 0.);
                    assert_eq!(slide(Kind::Cheek, side, 1., p), [0., 0.]);
                }
            }
            assert!(slide(Kind::Cheek, side, 1., [39., -77., 1660.])[1] > 5.);
        }
    }

    /// The hairs of a brow keep their distances while it rises. A living eyelid has spare skin
    /// folded under the brow. Here a narrow band stretches in its place, by no more than 3.5 times,
    /// and it never turns over.
    #[test]
    fn a_brow_rises_as_one_piece() {
        for kind in [Kind::BrowIn, Kind::BrowOut] {
            for x in [12., 20., 30., 40., 48.] {
                let up = |z: f64| slide(kind, 1., 1., [x, -90., z])[1];
                let mut z = 1690.;
                while z < 1740. {
                    let stretch = 1. + (up(z + 0.5) - up(z)) / 0.5;
                    assert!(
                        (0.7..3.5).contains(&stretch),
                        "{kind:?} at {x}, {z}: {stretch}"
                    );
                    z += 0.5;
                }
                let band = [1698., 1702.].map(up);
                assert!(
                    (band[1] - band[0]).abs() < 0.25 * 4.,
                    "{kind:?} at {x}: {band:?}"
                );
            }
        }
    }

    #[test]
    fn raising_the_tail_unfolds_both_outer_lids_without_a_strain_spike() {
        for side in [-1., 1.] {
            for ix in 140..=216 {
                let x = f64::from(ix) * 0.25;
                let up = |z| slide(Kind::BrowOut, side, 1., [x, -90., z])[1];
                for iz in 0..96 {
                    let z = 1688. + f64::from(iz) * 0.125;
                    let stretch = 1. + (up(z + 0.125) - up(z)) / 0.125;
                    assert!(
                        (0.7..3.5).contains(&stretch),
                        "side {side} at {x}, {z}: {stretch}"
                    );
                }
                assert!((up(1702.) - up(1698.)).abs() < 1.);
            }
        }
    }

    #[test]
    fn an_action_of_one_side_leaves_the_other() {
        for kind in [
            Kind::BrowIn,
            Kind::BrowOut,
            Kind::BrowLow,
            Kind::Cheek,
            Kind::Nose,
        ] {
            for z in [1640., 1660., 1701., 1720.] {
                let far = slide(kind, 1., 1., [-ACROSS - 0.1, -90., z]);
                assert_eq!(far, [0.; 2], "{kind:?} at {z}");
                assert_eq!(slide(kind, 1., 1., [0., -90., z])[0], 0.);
            }
        }
    }
}
