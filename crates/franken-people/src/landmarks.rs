//! Bones and tendons that show through the skin of every adult: the collarbones with the hollows
//! around them, the notch at the base of the throat, the neck muscles that run down to it, the
//! shoulder blades and the edge of the ribs. Fat softens them. Coordinates are millimetres on the
//! authored form of 1800 mm, and heights are along the skin's normal.
use crate::{
    Point,
    basis::{Basis, Region},
    math::{add, cross, dot, length, mix, mul, normals, sub},
    shape::{bump, smooth},
};
use std::sync::OnceLock;

/// A line on the left half of the skin. `profile` gives the height for a place along the line, from
/// 0 to 1, and a distance across it. The distance grows to the left of the direction of travel,
/// seen from outside the body.
struct Line {
    path: &'static [Point],
    profile: fn(f64, f64) -> f64,
}

/// A mound or a pit: centre, radius and height.
type Spot = (Point, f64, f64);

const LINES: [Line; 6] = [
    // Collarbone, from the breastbone to the tip of the shoulder. It stands out most over its
    // inner two thirds. The skin sinks in behind it and, near the shoulder, below it.
    Line {
        path: &[
            [15., -84., 1466.],
            [48., -84., 1470.],
            [88., -75., 1476.],
            [128., -56., 1487.],
            [168., -28., 1507.],
        ],
        profile: |t, a| {
            (5.4 - 1.8 * smooth(t, 0.55, 1.)) * bump(a, 0., 9.5)
                - 5.6 * bump(t, 0.47, 0.27) * bump(a, 24., 15.)
                - 3.8 * bump(t, 0.66, 0.24) * bump(a, -21., 14.)
        },
    },
    // Neck muscle from the breastbone up towards the ear.
    Line {
        path: &[[11., -80., 1474.], [26., -56., 1508.], [44., -34., 1546.]],
        profile: |t, a| 3.4 * smooth(t, 1., 0.35) * bump(a, 0., 9.),
    },
    // Inner border of the shoulder blade, from its upper corner to its tip. The blade lifts the
    // skin on the outer side.
    Line {
        path: &[
            [66., 91., 1470.],
            [68., 109., 1430.],
            [73., 121., 1378.],
            [90., 116., 1308.],
        ],
        profile: |t, a| {
            smooth(t, 1., 0.8)
                * smooth(t, 0., 0.3)
                * (4.6 * smooth(a, 8., -20.) * smooth(a, -85., -38.) - 3.6 * bump(a, 13., 18.))
        },
    },
    // Spine of the shoulder blade, out to the tip of the shoulder.
    Line {
        path: &[
            [70., 104., 1440.],
            [112., 95., 1455.],
            [150., 80., 1473.],
            [176., 48., 1500.],
        ],
        profile: |t, a| {
            4.2 * smooth(t, -0.1, 0.25) * smooth(t, 1.3, 0.6) * bump(a, 0., 13.)
                - 3. * bump(t, 0.5, 0.3) * bump(a, 27., 18.)
        },
    },
    // Edge of the ribs, from the end of the breastbone around to the flank.
    Line {
        path: &[
            [6., -118., 1276.],
            [36., -119., 1246.],
            [76., -110., 1200.],
            [116., -86., 1152.],
        ],
        profile: |t, a| {
            smooth(t, 0., 0.3)
                * smooth(t, 1., 0.5)
                * (1.7 * bump(a, 15., 19.) - 1.5 * bump(a, -13., 18.))
        },
    },
    // The authored sections of the back meet in a level edge below the blades. Round it off.
    Line {
        path: &[[20., 122., 1305.], [80., 113., 1305.], [140., 82., 1305.]],
        profile: |t, a| -2.4 * smooth(t, 0., 0.2) * smooth(t, 1., 0.8) * bump(a, 0., 22.),
    },
];

/// The chest of a man. The authored sections have a level ledge under the muscle, which is filled
/// from below. The lower border of the muscle rises towards the armpit, where it narrows.
const CHEST: [Line; 2] = [
    Line {
        path: &[
            [8., -119., 1309.],
            [60., -116., 1309.],
            [100., -102., 1309.],
            [148., -73., 1309.],
        ],
        profile: |t, a| {
            let along = 3.6 + 3.8 * smooth(t, 0.05, 0.3) - 3. * smooth(t, 0.65, 1.);
            along
                * if a > 0. {
                    smooth(a, 19., 0.)
                } else {
                    smooth(a, -52., 0.)
                }
        },
    },
    Line {
        path: &[
            [22., -127., 1318.],
            [60., -127., 1306.],
            [104., -114., 1314.],
            [138., -94., 1338.],
            [160., -80., 1366.],
        ],
        profile: |t, a| {
            smooth(t, 0., 0.25)
                * smooth(t, 1.05, 0.8)
                * (2.6 * bump(a, 17., 20.) - 2. * bump(a, -9., 15.))
        },
    },
];

const SPOTS: [Spot; 6] = [
    // Notch above the breastbone.
    ([0., -77., 1482.], 15., -8.5),
    // Inner end of the collarbone.
    ([17., -85., 1465.], 10., 2.2),
    // Tip of the shoulder.
    ([174., 4., 1520.], 17., 2.6),
    // Lower tip of the shoulder blade.
    ([98., 111., 1316.], 26., 4.),
    // Lowest and most prominent bone of the neck.
    ([0., 80., 1506.], 13., 3.4),
    // Front corner of the hip bone.
    ([122., -74., 1002.], 17., 3.2),
];

/// Height of these lines above the authored skin at a point on its left half with this normal.
fn drawn(lines: &[Line], p: Point, n: Point) -> f64 {
    let mut out = 0.;
    for line in lines {
        let count = (line.path.len() - 1) as f64;
        let mut best = (f64::INFINITY, 0., 0.);
        for (i, pair) in line.path.windows(2).enumerate() {
            let along = sub(pair[1], pair[0]);
            let t = (dot(sub(p, pair[0]), along) / dot(along, along)).clamp(0., 1.);
            let gap = sub(p, add(pair[0], mul(along, t)));
            let far = length(gap);
            if far < best.0 {
                // Past an end of the line the whole distance counts as across, so the height fades.
                let across = far.copysign(dot(gap, cross(n, along)));
                best = (far, (i as f64 + t) / count, across);
            }
        }
        if best.0 < 100. {
            out += (line.profile)(best.1, best.2);
        }
    }
    out
}

/// How far from the middle line, in millimetres, the two halves of the field round into each other.
const MIDLINE: f64 = 6.;

/// Heights at a point of the authored skin: of the bones, and of a man's chest.
fn heights(p: Point, n: Point) -> [f64; 2] {
    let side = if p[0] < 0. { -1. } else { 1. };
    let n = [side * n[0], n[1], n[2]];
    // The spots are round, and those on the middle line are their own mirror images.
    let spots: f64 = SPOTS
        .iter()
        .map(|&(centre, radius, tall)| {
            tall * bump(length(sub([side * p[0], p[1], p[2]], centre)), 0., radius)
        })
        .sum();
    // Every line is drawn on the left half. The right half folds onto it, but not at a sharp edge:
    // the ends of the collarbone and neck muscle that reach towards the throat would then meet in
    // a crease down the front. Folded smoothly, the field has no slope across the middle.
    let folded = [p[0].hypot(MIDLINE), p[1], p[2]];
    // The detailed head joins the body above this.
    let below = smooth(p[2], 1532., 1512.);
    [drawn(&LINES, folded, n) + spots, drawn(&CHEST, folded, n)].map(|h| h * below)
}

/// Every vertex that moves, with its heights in millimetres.
fn field(basis: &Basis) -> &'static [(u32, [f64; 2])] {
    static FIELD: OnceLock<Vec<(u32, [f64; 2])>> = OnceLock::new();
    FIELD.get_or_init(|| {
        let rest: Vec<_> = basis.points.iter().map(|&p| mul(p, 1000.)).collect();
        let ns = normals(&rest, &basis.faces);
        rest.iter()
            .zip(&ns)
            .zip(&basis.regions)
            .enumerate()
            .filter(|(_, (_, region))| matches!(region, Region::Body | Region::Arm | Region::Head))
            .filter(|(_, ((p, _), _))| p[2] > 930. && p[0].abs() < 215.)
            .map(|(i, ((&p, &n), _))| (i as u32, heights(p, n)))
            .filter(|(_, h)| h.iter().any(|h| h.abs() > 0.01))
            .collect()
    })
}

/// Raise the landmarks on both ends of the mass solve by the same field, in metres. As with the
/// other relief, only the horizontal part grows with the breadth, which keeps volume quadratic.
pub(crate) fn apply(
    basis: &Basis,
    lo: &mut [Point],
    hi: &mut [Point],
    [low, high]: [f64; 2],
    [bones, chest]: [f64; 2],
) {
    if bones <= 0. && chest <= 0. {
        return;
    }
    let middle: Vec<_> = lo
        .iter()
        .zip(hi.iter())
        .map(|(&a, &b)| mix(a, b, (1. - low) / (high - low)))
        .collect();
    let ns = normals(&middle, &basis.faces);
    for &(i, h) in field(basis) {
        let i = i as usize;
        let d = mul(ns[i], h[0] * bones + h[1] * chest);
        for (p, scale) in [(&mut lo[i], low), (&mut hi[i], high)] {
            *p = add(*p, [d[0] * scale, d[1] * scale, d[2]]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Body, Request, parse};

    /// Depth of the throat notch behind the skin at its sides, and height of the
    /// collarbone over the hollow behind it, in millimetres on the fitted person.
    fn relief(who: &str) -> [f64; 2] {
        let request: Request = parse(who).unwrap();
        let body = Body::fit(&request).unwrap();
        let basis = Basis::get().unwrap();
        let at = |p: Point| {
            let far = |q: &Point| length(sub(mul(*q, 1000.), p));
            let i = (0..basis.points.len())
                .min_by(|&a, &b| far(&basis.points[a]).total_cmp(&far(&basis.points[b])))
                .unwrap();
            mul(body.vertices()[i], 1000.)
        };
        let sides = mix(at([25., -74., 1482.]), at([-25., -74., 1482.]), 0.5);
        // The skin slopes back towards the neck. Compare the middle with a straight line
        // from the bone to the neck above the hollow.
        let (bone, hollow, neck) = (
            at([78., -78., 1474.]),
            at([78., -58., 1494.]),
            at([78., -38., 1514.]),
        );
        let chord = sub(neck, bone);
        let sag = sub(hollow, bone);
        let across = sub(sag, mul(chord, dot(sag, chord) / dot(chord, chord)));
        [at([0., -77., 1482.])[1] - sides[1], length(across)]
    }

    #[test]
    fn bones_show_on_lean_adults_and_sink_into_heavy_ones() {
        let [lean, usual, heavy] = [
            "30y man 180cm 65kg",
            "30y man 180cm 80kg",
            "30y man 180cm 120kg",
        ]
        .map(relief);
        for i in 0..2 {
            let all = [lean[i], usual[i], heavy[i]];
            assert!(
                all[0] > all[1] && all[1] > all[2] && all[0] > all[2] + 1.5,
                "{all:?}"
            );
        }
    }

    #[test]
    fn both_sides_of_the_body_are_alike() {
        // Points and normals away from any line that the mirror could swap.
        for (p, n) in [
            ([88., -75., 1476.], [0.3, -0.9, 0.3]),
            ([70., 118., 1400.], [0.1, 0.99, 0.1]),
            ([60., -127., 1312.], [0.1, -0.98, -0.2]),
        ] {
            let other = |v: Point| [-v[0], v[1], v[2]];
            let here = heights(p, n);
            assert_eq!(here, heights(other(p), other(n)));
            assert!(here.iter().any(|h| h.abs() > 0.5), "{here:?}");
        }
    }

    #[test]
    fn no_crease_runs_down_the_middle_of_the_throat() {
        // The collarbones and neck muscles end near the middle. Folded at a sharp edge, their
        // two halves met at an angle, and the field changed by 0.37 mm in the first millimetre.
        let n = [0., -0.96, 0.28];
        for z in (1430..1525).step_by(5).map(f64::from) {
            for y in [-70., -80., -90.] {
                let [middle, off] = [0., 1.].map(|x| heights([x, y, z], n)[0]);
                assert!((off - middle).abs() < 0.15, "{y} {z}: {middle} {off}");
            }
        }
    }

    #[test]
    fn landmarks_leave_the_seam_of_the_head_alone() {
        let basis = Basis::get().unwrap();
        let moved = field(basis);
        assert!(moved.len() > 5000);
        assert!(
            moved
                .iter()
                .all(|&(i, _)| basis.points[i as usize][2] < 1.532)
        );
        assert!(moved.iter().all(|(_, h)| h.iter().all(|h| h.abs() < 14.)));
    }
}
