//! Proportions of the head, and what makes one face differ from the next.
//!
//! The authored head has one set of proportions. A smooth displacement brings an adult's to
//! the average of surveyed people of the same sex, height and weight. A seed then draws an
//! individual around that average, with the spread and the correlations of the survey. Skin,
//! eyes, teeth, ears, hair roots and joints all pass through the same displacement.
//! Lengths are authored millimetres, before the head is fitted to a body.
use crate::{
    Point, Sex,
    shape::{bump, smooth},
};

/// Head breadth and length, cheekbones, jaw angles, nose width, mouth width, nose height,
/// face height, nose projection, distance between the pupils, narrowest forehead and nasal root.
const DIMS: usize = 12;
/// Dimensions with landmarks on the authored head. Only the spread is used of the others.
const SOLVED: usize = 10;

/// For each dimension the mean in millimetres at 1.78 m and 78 kg for a man or 1.65 m and
/// 60 kg for a woman, its change per 100 mm of stature and per unit of log mass, and the
/// spread that remains. NIOSH survey of 2003, 2,539 men and 1,448 women.
type Table = [[f64; 4]; DIMS];
const MAN: Table = [
    [151.3, -0.39, 12.47, 5.49],
    [196.8, 2.98, 9.85, 6.71],
    [140.5, -1.45, 21.66, 5.67],
    [114.4, -3.77, 38.59, 8.33],
    [36.9, -0.42, 5.77, 4.69],
    [51.0, 0.19, 4.85, 4.15],
    [52.3, 1.08, -0.79, 4.06],
    [122.8, 2.20, 7.27, 6.71],
    [20.9, 0.66, 0.75, 2.69],
    [64.4, 0.19, 5.52, 3.62],
    [104.4, 0.22, 9.91, 5.42],
    [16.4, -0.07, 2.21, 2.25],
];
const WOMAN: Table = [
    [146.1, 0.39, 4.52, 5.61],
    [186.9, 3.81, 8.04, 6.57],
    [133.4, -0.22, 12.44, 5.72],
    [105.8, -2.57, 22.37, 7.55],
    [33.7, -0.79, 8.47, 4.49],
    [47.7, -0.06, 6.53, 4.16],
    [48.0, 1.11, 0.09, 3.72],
    [113.2, 2.20, 7.40, 5.85],
    [19.2, 1.11, 0.20, 2.57],
    [61.9, 0.40, 5.84, 3.65],
    [101.5, 0.64, 8.51, 5.01],
    [16.2, -0.07, 1.95, 1.98],
];
/// Correlations of what height and weight leave unexplained, both sexes averaged.
const TOGETHER: [&[f64]; DIMS] = [
    &[1.],
    &[0.04, 1.],
    &[0.58, -0.03, 1.],
    &[0.30, 0.01, 0.50, 1.],
    &[0.10, 0.12, 0.21, 0.14, 1.],
    &[0.04, 0.16, 0.15, 0.06, 0.51, 1.],
    &[0.03, 0.06, -0.02, -0.08, -0.08, 0.06, 1.],
    &[0.12, 0.23, 0.13, 0.06, 0.17, 0.15, 0.48, 1.],
    &[-0.01, 0.07, -0.03, -0.05, -0.29, -0.10, 0.30, 0.13, 1.],
    &[0.23, 0.19, 0.40, 0.19, 0.48, 0.36, -0.01, 0.21, -0.16, 1.],
    &[
        0.33, 0.21, 0.40, 0.24, 0.19, 0.19, 0.04, 0.19, -0.04, 0.46, 1.,
    ],
    &[
        0.14, 0.19, 0.24, 0.20, 0.23, 0.15, -0.10, 0.16, -0.11, 0.33, 0.30, 1.,
    ],
];

/// Features outside that survey, and their spread in millimetres. The spread of the ears is
/// from ANSUR II, the others are estimates. The last five set the two sides apart.
const FREE: usize = 18;
const SPREAD: [f64; FREE] = [
    2.4, 1.5, 3.2, 1.0, 1.5, 0.8, 1.9, 1.4, 1.5, 1.6, 2.0, 2.8, 1.4, 0.9, 0.7, 0.4, 0.5, 0.5,
];
/// Half the height and half the breadth of an ear among the features above.
const EAR: [usize; 2] = [10, 12];

/// Centre of the authored left globe in millimetres. Mirror X for the right eye.
pub(crate) const EYE_CENTRE: Point = [32.1, -67.5, 1688.3];

/// Radius of the spherical sclera and height of the cap at the pupil, in rest mm.
pub(crate) const GLOBE_RADIUS: f64 = 12.10;
pub(crate) const CORNEAL_RISE: f64 = 1.08;

/// The skin in front of the eye, used to solve pupil spacing.
pub(crate) const EYE: Point = [EYE_CENTRE[0], -80., EYE_CENTRE[2]];

/// Left mouth corner on the authored skin in millimetres. Mirror X for the right.
pub(crate) const MOUTH_CORNER_MM: Point = [23.4, -89.7, 1619.];

/// Landmarks on the authored skin: side of the skull, brow, back of the skull, cheekbone, jaw
/// angle, wing of the nose, corner of the mouth, root, base and tip of the nose, chin, pupil.
const MARKS: [Point; 12] = [
    [74.1, 22.6, 1723.],
    [0., -93.5, 1700.6],
    [0., 105.7, 1699.2],
    [71.2, -16.2, 1671.8],
    [58.7, 11., 1605.],
    [19.8, -94.5, 1644.],
    MOUTH_CORNER_MM,
    [0., -91.9, 1690.],
    [0., -94.3, 1636.],
    [0., -111.3, 1648.5],
    [0., -64.2, 1571.5],
    EYE,
];

fn measure(map: impl Fn(Point) -> Point) -> [f64; SOLVED] {
    let m = MARKS.map(map);
    [
        2. * m[0][0],
        m[2][1] - m[1][1],
        2. * m[3][0],
        2. * m[4][0],
        2. * m[5][0],
        2. * m[6][0],
        m[7][2] - m[8][2],
        m[7][2] - m[10][2],
        m[8][1] - m[9][1],
        2. * m[11][0],
    ]
}

/// Independent draws from a normal distribution without its tails, scaled back to unit variance.
struct Draws(u64);
impl Draws {
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        loop {
            let [u, v] = [self.uniform(), self.uniform()];
            let n = (-2. * (1. - u).ln()).sqrt() * (std::f64::consts::TAU * v).cos();
            if n.abs() < 2. {
                return n / 0.8796;
            }
        }
    }
}

/// Draws with the correlations of the survey, by the Cholesky factor of the table.
fn together(draws: &mut Draws) -> [f64; DIMS] {
    let mut root = [[0.; DIMS]; DIMS];
    for i in 0..DIMS {
        for j in 0..=i {
            let rest = TOGETHER[i][j] - (0..j).map(|k| root[i][k] * root[j][k]).sum::<f64>();
            root[i][j] = if i == j {
                rest.sqrt()
            } else {
                rest / root[j][j]
            };
        }
    }
    let alone = [(); DIMS].map(|()| draws.normal());
    root.map(|row| row.iter().zip(alone).map(|(a, b)| a * b).sum())
}

/// Who a head belongs to.
pub(crate) struct Head {
    pub(crate) sex: Sex,
    pub(crate) height_m: f64,
    pub(crate) mass_kg: f64,
    /// 0 for a child, whom the surveys do not cover, and 1 for an adult.
    pub(crate) adult: f64,
    pub(crate) seed: u32,
}

#[derive(Clone, Copy)]
pub(crate) struct Face {
    size: [f64; DIMS],
    free: [f64; FREE],
}

impl Face {
    pub(crate) const AUTHORED: Self = Self {
        size: [0.; DIMS],
        free: [0.; FREE],
    };

    /// Find the displacement that gives the wanted proportions once `map` has fitted the head
    /// to its body. Seed 0 is the average face of people of this size.
    pub(crate) fn new(head: &Head, map: impl Fn(&Self, Point) -> Point) -> Self {
        let (table, height, mass, ear) = match head.sex {
            Sex::Male => (&MAN, 1.78, 78_f64, [-2.7, -2.5]),
            Sex::Female => (&WOMAN, 1.65, 60., [-3.1, -2.5]),
        };
        let mut out = Self::AUTHORED;
        let mut own = [0.; DIMS];
        if head.seed > 0 {
            let mut draws = Draws(u64::from(head.seed) << 20);
            own = together(&mut draws);
            out.free = SPREAD.map(|sd| sd * draws.normal());
        }
        for (i, smaller) in EAR.into_iter().zip(ear) {
            out.free[i] += head.adult * smaller;
        }
        // The survey has few people beyond these sizes.
        let taller = ((head.height_m - height) * 10.).clamp(-2.5, 2.5);
        let heavier = (head.mass_kg / mass).ln().clamp(-0.5, 0.6);
        let at = |face: &Self| measure(|p| map(face, p));
        let start = at(&Self::AUTHORED);
        let scale = (start[1] / table[1][0]).clamp(0.5, 1.2);
        let want: [f64; DIMS] = std::array::from_fn(|i| {
            let [mean, by_height, by_mass, sd] = table[i];
            let average = start.get(i).map_or(0., |from| {
                from + (mean + by_height * taller + by_mass * heavier - from) * head.adult
            });
            average + sd * scale * own[i]
        });
        out.size[SOLVED..].copy_from_slice(&want[SOLVED..]);
        for _ in 0..4 {
            let now = at(&out);
            let mut rows = [[0.; SOLVED + 1]; SOLVED];
            for j in 0..SOLVED {
                let mut near = out;
                near.size[j] += 1.;
                let moved = at(&near);
                for i in 0..SOLVED {
                    rows[i][j] = moved[i] - now[i];
                }
            }
            for i in 0..SOLVED {
                rows[i][SOLVED] = want[i] - now[i];
            }
            for (gain, step) in out.size.iter_mut().zip(solve(rows)) {
                *gain = (*gain + step).clamp(-24., 24.);
            }
        }
        out
    }

    /// Displacement of an authored point of the head or neck.
    pub(crate) fn shift(&self, p: Point) -> Point {
        // The whole throat takes up a longer or shorter face.
        let gate = smooth(p[2], 1498., 1564.) * smooth(p[0].abs(), 120., 80.);
        if gate == 0. {
            return [0.; 3];
        }
        let side = if p[0] < 0. { -1. } else { 1. };
        let eye = [side * EYE[0], EYE[1], EYE[2]];
        // An eye moves as one piece with its lids, so that these still fit it.
        let away = (p[0] - eye[0]).hypot(1.35 * (p[2] - eye[2]));
        let hold = smooth(away, 31.5, 17.) * smooth(p[1], -28., -50.);
        let mut d = self.field(p);
        if hold > 0. {
            let whole = self.field(eye);
            for i in 0..3 {
                d[i] += (whole[i] - d[i]) * hold;
            }
        }
        // The crown keeps its height, which is the height of the person.
        d[2] *= smooth(p[2], 1798., 1755.);
        d.map(|v| v * gate)
    }

    fn field(&self, [x, y, z]: Point) -> Point {
        let a = x.abs();
        let s = if x < 0. { -1. } else { 1. };
        let [skull, length, cheekbone, jaw, ..] = self.size;
        let [.., wing, mouth, nose, chin, tip, pupils, brow, root] = self.size;
        let f = &self.free;
        let front = smooth(y, 38., -38.);
        let face = smooth(y, -52., -84.);
        // Sideways, half of each breadth on either side.
        let vault = skull * a / 74. * smooth(z, 1655., 1712.);
        let arch = cheekbone * bump(z, 1662., 27.) * bump(y, -14., 46.) * smooth(a, 26., 66.);
        let angle = jaw * bump(z, 1604., 25.) * smooth(y, -76., -8.) * smooth(a, 10., 50.);
        let wings = wing * bump(z, 1642., 15.) * (a / 19.8).min(1.) * smooth(a, 40., 20.);
        let corners = mouth * bump(z, 1619., 15.) * (a / 23.4).min(1.) * smooth(a, 54., 24.);
        let orbits = pupils * smooth(a, 0., 21.) * smooth(a, 66., 42.) * bump(z, 1689., 31.);
        let temples = brow * bump(z, 1716., 20.) * smooth(a, 18., 56.) * smooth(y, 6., -44.);
        let bridge = root * bump(z, 1684., 13.) * (a / 9.).min(1.) * smooth(a, 19., 8.);
        let out =
            0.5 * (vault + arch + angle + temples + face * (wings + corners + orbits + bridge));
        let cheek = f[6] * bump(z, 1637., 17.) * bump(a, 45., 19.) * smooth(y, -8., -50.);
        let malar = f[7] * bump(z, 1663., 12.) * bump(a, 46., 17.) * smooth(y, -16., -56.);
        let soft = cheek + malar;
        let ear = smooth(a, 67., 77.) * bump(z, 1668., 60.) * smooth(y, -26., -8.);
        // Forwards. The nose grows from the plane of the face and takes its wings along, but not
        // the lip under it.
        let nasal = smooth(z, 1693., 1655.) * smooth(z, 1630., 1641.) * smooth(a, 29., 10.);
        let ahead = tip * nasal * smooth(y, -86., -110.)
            + f[0] * bump(z, 1588., 16.) * smooth(a, 34., 6.) * face
            + f[1] * bump(z, 1703. + 2. * bump(a, 29., 16.), 16.) * smooth(a, 61., 29.) * face
            - f[2] * smooth(z, 1706., 1776.) * smooth(y, -14., -78.)
            + f[3] * bump(z, 1671., 11.) * smooth(a, 15., 3.) * smooth(y, -84., -98.)
            + 0.9 * f[5] * bump(z, 1619., 9.) * smooth(a, 27., 7.) * face
            + 0.8 * soft;
        // Upwards. The two spans of the face stretch evenly, and the throat takes it up.
        let spans = nose * smooth(z, 1688., 1637.) + (chin - nose) * smooth(z, 1635., 1574.);
        let v = (z - 1619.) / 7.;
        let lips = v * (-v * v).exp() * smooth(a, 27., 7.);
        let brows = bump(z, 1705., 9.) * smooth(a, 4., 18.) * smooth(a, 60., 42.);
        let up = f[4] * bump(z, 1648., 10.) * smooth(a, 22., 4.) * smooth(y, -95., -110.)
            + f[10] * ear * (z - 1668.) / 34.
            - front * spans
            + face
                * (f[5] * lips
                    + (f[8] + s * f[17]) * brows
                    + f[9] * bump(z, 1619., 15.) * smooth(a, 42., 18.)
                    + f[15] * s * smooth(a, 0., 20.) * bump(z, 1690., 22.)
                    + f[16] * x / 25. * bump(z, 1619., 13.) * smooth(a, 46., 22.));
        let aside = f[13] * smooth(z, 1642., 1590.) * front
            + f[14] * bump(z, 1647., 15.) * smooth(a, 26., 8.) * smooth(y, -84., -100.);
        [
            s * (out + 0.6 * soft + f[11] * smooth(a, 71., 86.) * ear) + aside,
            length * smooth(y, -22., 96.) * smooth(z, 1600., 1672.) - ahead
                + f[12] * ear * (y - 8.) / 20.,
            up,
        ]
    }
}

/// Gaussian elimination with row exchange.
fn solve(mut m: [[f64; SOLVED + 1]; SOLVED]) -> [f64; SOLVED] {
    for i in 0..SOLVED {
        let best = (i..SOLVED)
            .max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs()))
            .unwrap_or(i);
        m.swap(i, best);
        let pivot = m[i];
        for (k, row) in m.iter_mut().enumerate() {
            if k != i {
                let r = row[i] / pivot[i];
                for (a, b) in row.iter_mut().zip(pivot) {
                    *a -= r * b;
                }
            }
        }
    }
    std::array::from_fn(|i| m[i][SOLVED] / m[i][i])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Body, basis::Region, parse};

    fn body(who: &str, seed: u32) -> Body {
        let mut request = parse(who).unwrap();
        request.face = seed;
        Body::fit(&request).unwrap()
    }
    fn at(b: &Body, p: Point) -> Point {
        let region = if p[2] < 1567. {
            Region::Body
        } else {
            Region::Head
        };
        b.shape.map(region, p.map(|a| a * 0.001)).map(|a| a * 1000.)
    }

    #[test]
    fn average_faces_have_surveyed_proportions() {
        for (who, table, taller, mass) in [
            ("35y man 173cm 70kg", MAN, -0.5, 70. / 78.),
            ("28y man 188cm 95kg", MAN, 1., 95. / 78.),
            ("35y woman 160cm 54kg", WOMAN, -0.5, 54. / 60.),
            ("28y woman 172cm 72kg", WOMAN, 0.7, 72. / 60_f64),
        ] {
            let b = body(who, 0);
            let got = measure(|p| at(&b, p));
            for (i, got) in got.into_iter().enumerate() {
                let [mean, by_height, by_mass, sd] = table[i];
                let want = mean + by_height * taller + by_mass * f64::ln(mass);
                assert!(
                    (got - want).abs() < 0.2 * sd,
                    "{who} {i}: {got:.1} for {want:.1}"
                );
            }
        }
    }

    #[test]
    fn faces_vary_and_go_together_as_surveyed() {
        const PEOPLE: usize = 4000;
        let all: Vec<_> = (0..PEOPLE as u64)
            .map(|seed| together(&mut Draws(seed << 20)))
            .collect();
        for i in 0..DIMS {
            for j in 0..=i {
                let mean = all.iter().map(|v| v[i] * v[j]).sum::<f64>() / PEOPLE as f64;
                let want = TOGETHER[i][j];
                assert!(
                    (mean - want).abs() < 0.06,
                    "{i} {j}: {mean:.3} for {want:.3}"
                );
            }
        }
    }

    #[test]
    fn a_face_keeps_its_eyes_rigid_and_never_folds() {
        for who in [
            "28y man 178cm 78kg",
            "26y woman 165cm 60kg",
            "70y man 165cm 120kg",
            "3y girl 95cm 14kg",
        ] {
            for seed in 0..40 {
                let mut request = parse(who).unwrap();
                request.face = seed;
                let basis = crate::basis::Basis::get().unwrap();
                let shape = crate::shape::Shape::new(&request.resolve().unwrap(), 0.5, basis);
                // A constant shift on the face alone does not keep the
                // eye round. Check the complete fitted map as well. A
                // neutral pupil must still face along the anterior axis.
                for side in [-1., 1.] {
                    let mut centre = EYE_CENTRE;
                    centre[0] *= side;
                    let fitted = |p: Point| shape.map(Region::Head, p.map(|a| a * 0.001));
                    let origin = fitted(centre);
                    let mut radius = 0.;
                    for i in 0..3 {
                        for direction in [-1., 1.] {
                            let mut rim = centre;
                            rim[i] += direction * 12.;
                            let delta = crate::math::sub(fitted(rim), origin);
                            let extent = direction * delta[i];
                            if radius == 0. {
                                radius = extent;
                            }
                            assert!(
                                extent > 0. && (extent - radius).abs() < 1e-10,
                                "{who} {seed} {rim:?}: {delta:?}"
                            );
                            for (j, step) in delta.iter().enumerate() {
                                assert!(
                                    i == j || step.abs() < 1e-10,
                                    "{who} {seed} {rim:?}: {delta:?}"
                                );
                            }
                        }
                    }
                }
                let face = shape.face;
                let eye = face.shift(EYE);
                for turn in 0..16 {
                    let t = f64::from(turn) * std::f64::consts::TAU / 16.;
                    let lid = [EYE[0] + 15. * t.cos(), EYE[1], EYE[2] + 9. * t.sin()];
                    let d = face.shift(lid);
                    assert!((0..3).all(|i| (d[i] - eye[i]).abs() < 1e-9));
                }
                // The stretch in every direction stays well above zero.
                for i in 0..1500 {
                    let mut draws = Draws(i);
                    let p = [
                        190. * draws.uniform() - 95.,
                        215. * draws.uniform() - 112.,
                        300. * draws.uniform() + 1498.,
                    ];
                    let grid = std::array::from_fn::<_, 3, _>(|j| {
                        let step = |h: f64| {
                            let mut q = p;
                            q[j] += h;
                            face.shift(q)
                        };
                        let (a, b) = (step(0.05), step(-0.05));
                        std::array::from_fn::<_, 3, _>(|k| {
                            (a[k] - b[k]) * 10. + f64::from(u8::from(j == k))
                        })
                    });
                    let [a, b, c] = grid;
                    let volume = a[0] * (b[1] * c[2] - b[2] * c[1])
                        - a[1] * (b[0] * c[2] - b[2] * c[0])
                        + a[2] * (b[0] * c[1] - b[1] * c[0]);
                    assert!(volume > 0.15, "{who} {seed} {p:.1?}: {volume:.2}");
                }
            }
        }
    }

    #[test]
    fn a_seed_is_one_person_and_no_seed_changes_no_identity() {
        let [a, b, c] = [0, 7, 8].map(|seed| body("28y man 178cm 78kg", seed));
        let same = body("28y man 178cm 78kg", 7);
        assert!(b.vertices == same.vertices && b.person().id == same.person().id);
        assert!(a.person().id != b.person().id && b.person().id != c.person().id);
        let widest = |p: &Body, q: &Body| {
            (p.vertices.iter().zip(&q.vertices))
                .map(|(p, q)| crate::math::dist(*p, *q))
                .fold(0., f64::max)
        };
        assert!(widest(&b, &c) > 0.003);
        let plain = serde_json::to_string(&a.person().request).unwrap();
        assert!(!plain.contains("face"), "{plain}");
        // Mass and height still close with every face.
        assert!((b.report().mass_proxy_kg - 78.).abs() < 1e-6);
    }
}
