//! Short creases on the mobile skin around the eyes and mouth.
//! Distances in the undeformed head, in mm. Depths and branching
//! are modelling choices. The large folds belong to the Sculta surface.
use super::{Point, bell, grain, patches, smooth};

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub(super) struct Folds {
    pub depth: f64,
    pub ridge: f64,
}

impl Folds {
    // A narrow trough and a wider bank. Change either slope locally
    // without drawing a dark line of constant width along the face.
    fn add(&mut self, across: f64, width: f64, depth: f64) {
        let t = across / width;
        self.depth += depth * bell(t, 0., 1.);
        self.ridge += depth * (0.23 * bell(t, 1.92, 1.34) + 0.15 * bell(t, -1.8, 1.08));
    }
}

pub(super) fn folds([x, y, z]: Point, field: i32, age: f64) -> Folds {
    let mut shape = Folds::default();
    let r = x.abs();
    let gate = age * smooth(y, -32., -68.) * smooth(r, 6., 17.) * smooth(r, 68., 55.);
    if gate == 0. || !(1584. ..1705.).contains(&z) {
        return shape;
    }
    let side = if x < 0. { 877 } else { 1217 };
    let value = |id: i32| grain(id + side, field);
    let along = |s: f64, id| patches([s, 71. * value(id), 53. * value(id + 1)], 1.);
    let broken = |s, id| smooth(along(s, id), -0.54, 0.29);

    // The folds converge just beyond the lateral canthus, then
    // diverge over the cheek. Each has its own length, split and fade.
    let u = r - 43.8;
    let v = z - 1688.3;
    if u > 0. && v > -26. {
        for (i, pitch) in [-0.88, -0.55, -0.255, -0.01, 0.22, 0.51]
            .into_iter()
            .enumerate()
        {
            let k = i as i32 * 21;
            let start = 0.55 + 3.1 * value(k);
            let end = 10. + 11.8 * value(k + 1);
            let fade = smooth(u, start, start + 3.7) * smooth(u, end + 2.3, end - 4.);
            if fade == 0. {
                continue;
            }
            let offset = v + 0.38 - (pitch + 0.14 * (value(k + 2) - 0.5)) * u
                + 0.019 * (value(k + 3) - 0.5) * u * u
                + 1.01 * along(0.21 * u, k + 4)
                + 0.21 * along(1.09 * u, k + 6);
            let depth = gate
                * fade
                * (0.167 + 0.239 * value(k + 8))
                * (0.22 + 0.78 * broken(0.37 * u, k + 9));
            shape.add(offset, 0.21 + 0.23 * value(k + 11), depth);
            let fork = u - 2.7 - 5.6 * value(k + 12);
            let direction = if value(k + 13) < 0.5 { -1. } else { 1. };
            shape.add(
                offset - direction * (0.23 * fork + 0.26 * along(0.65 * u, k + 14)),
                0.23,
                0.56 * depth * smooth(fork, 0., 1.6),
            );
        }
    }

    // Broken arcs below the lower roll. The skin toward the temple
    // folds into shorter creases as the fan crosses this bank.
    let dx = r - 32.1;
    if (-24. ..-4.).contains(&v) && dx.abs() < 23. {
        let fade = smooth(v, -4., -6.) * smooth(v, -24., -17.) * smooth(dx.abs(), 23., 16.);
        for i in 0..5 {
            let k = 200 + i * 17;
            let h = 7.6 + 1.83 * f64::from(i) + 1.1 * value(k);
            let roll = v + h - (0.011 + 0.009 * value(k + 1)) * dx * dx + 0.047 * dx;
            let at = roll + 0.58 * along(dx * 0.28, k + 3) + 0.16 * along(dx * 1.21, k + 5);
            let depth = gate
                * fade
                * (0.112 + 0.184 * value(k + 7))
                * bell(dx, 7. * value(k + 8), 11. + 5. * value(k + 9));
            shape.add(
                at,
                0.23 + 0.22 * value(k + 10),
                depth * broken(dx * 0.42, k + 12),
            );
        }
    }

    // The line from the ala is tied to the groove in sculpt/face.py.
    // Stop short of the lip. Below it the small descending folds start
    // just lateral to the corner and run into the chin.
    if (1584. ..1655.).contains(&z) && r < 54. {
        let h = 1647. - z;
        let base = 21.35 + 0.64 * h - 0.0108 * (1638. - z).powi(2) + 0.020 * x;
        let along_nose = gate
            * smooth(h, -2., 5.)
            * smooth(h, 33., 19.)
            * (0.53 + 0.47 * broken(0.165 * h, 310));
        let d = r - base + 0.59 * along(0.18 * h, 313) + 0.16 * along(1.31 * h, 315);
        shape.add(d, 0.61, 0.33 * along_nose);
        shape.add(
            d - 1.39 - 0.61 * along(0.19 * h, 320),
            0.24,
            0.094 * along_nose * broken(0.28 * h, 322),
        );

        let t = 1618. - z;
        let lower = gate * smooth(t, -6., 2.) * smooth(t, 31., 12.);
        for i in 0..3 {
            let k = 347 + i * 17;
            let axis = 29.1 + 2.8 * f64::from(i) + 0.55 * value(k) + 0.22 * t - 0.011 * t * t;
            let folded = r - axis + 0.68 * along(0.19 * t, k + 1) + 0.21 * along(1.07 * t, k + 3);
            shape.add(
                folded,
                0.18 + 0.32 * value(k + 5),
                lower * (0.08 + 0.12 * value(k + 6)) * broken(t * 0.15, k + 7),
            );
        }
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cheeks_carry_short_asymmetric_folds_without_marking_the_lips_or_eye() {
        for p in [
            [33., -82., 1687.],
            [14., -92., 1619.],
            [52., 19., 1688.],
            [36., -68., 1579.],
        ] {
            assert_eq!(folds(p, 11, 1.), Folds::default());
        }
        for (x, z) in [(46., 1677.), (24., 1672.), (19., 1626.), (24., 1600.)] {
            let mut varied = [0.; 3];
            for i in 0..81 {
                for j in 0..41 {
                    let p = [x + 0.2 * f64::from(i), -74., z + 0.3 * f64::from(j)];
                    let mark = folds(p, 3, 1.);
                    let young = folds(p, 3, 0.);
                    assert_eq!(young, Folds::default());
                    assert_eq!(folds(p, 3, 0.5).depth, 0.5 * mark.depth);
                    assert!(mark.depth.is_finite() && mark.ridge.is_finite());
                    varied[0] += mark.depth;
                    varied[1] += (mark.depth - folds([-p[0], p[1], p[2]], 3, 1.).depth).abs();
                    varied[2] += (mark.depth - folds(p, i32::MAX, 1.).depth).abs();
                }
            }
            assert!(varied.iter().all(|d| *d > 0.), "{x} {z} {varied:?}");
        }
    }
}
