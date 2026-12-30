//! Anatomical colour and microrelief coordinates evaluated in the rest section,
//! before joint deformation. Values passed to COLOR_0 are linear RGB.
use super::micro::{TILE_MM, bell, noise, patches};
use super::pack::Landmark;
use crate::{
    Body, Point, Sex, Tone,
    expression::lid_margins,
    math::{mix, mul},
    shape::smooth,
};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Surface {
    Face,
    Globe,
    Caruncle,
    Tear,
    Crown { upper: bool, premolar: bool },
}
impl Surface {
    pub(super) fn for_name(name: &str) -> Self {
        let mut fields = name.split('_');
        match fields.next() {
            Some("globe") => Self::Globe,
            Some("corner") => Self::Caruncle,
            Some("tear" | "film") => Self::Tear,
            Some(arch @ ("upper" | "lower")) => Self::Crown {
                upper: arch == "upper",
                premolar: fields.next() == Some("4"),
            },
            _ => Self::Face,
        }
    }
    pub(super) fn material(self) -> usize {
        match self {
            Self::Face => 0,
            Self::Globe => 1,
            Self::Caruncle => 2,
            Self::Tear => 3,
            Self::Crown { .. } => 4,
        }
    }
}

pub(super) const WRAPS: f64 = 16.;

pub(super) fn uv(kind: Surface, [x, y, z]: Point) -> [f64; 2] {
    match kind {
        Surface::Globe => [
            0.5 + (x - 32.1 * x.signum()) / 32.,
            0.5 - (z - 1688.3) / 32.,
        ],
        _ => {
            // Offset the periodic pore field in rest millimetres. The warp
            // depends only on the 3D point, so it agrees across the rear cut.
            let du = 0.19 * z + 2.8 * noise((x + 0.6 * y) / 19., z / 21., 2048);
            let dv = 0.14 * x + 2.3 * noise((x - 0.4 * y) / 17., z / 16., 2048);
            [
                x.atan2(13. - y) * WRAPS / TAU + du / TILE_MM,
                (dv - z) / TILE_MM,
            ]
        }
    }
}

pub(super) fn linear(rgb: Point) -> Point {
    rgb.map(|x| {
        let c = (x / 255.).clamp(0., 1.);
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}

fn display(c: Point) -> Point {
    c.map(|l| {
        255. * if l <= 0.003_130_8 {
            12.92 * l
        } else {
            1.055 * l.powf(1. / 2.4) - 0.055
        }
    })
}

/// Share of light that turns back at the surface of skin, refractive index 1.4. A spectrophotometer
/// that includes shine counts it. The renderer adds shine itself.
const SHINE: f64 = 0.0278;
/// White of daylight D65.
const WHITE: Point = [0.950_47, 1., 1.088_83];

/// Linear colour of the light that comes out of skin with this CIELAB colour.
pub(super) fn measured([l, a, b]: Point) -> Point {
    let y = (l + 16.) / 116.;
    let at = |f: f64| {
        let knee = 6. / 29.;
        let t = if f > knee {
            f.powi(3)
        } else {
            3. * knee * knee * (f - 4. / 29.)
        };
        t - SHINE
    };
    let f = [y + a / 500., y, y - b / 200.];
    let [x, y, z] = std::array::from_fn(|k| WHITE[k] * at(f[k]));
    [
        3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z,
        -0.969_266 * x + 1.876_010_8 * y + 0.041_556 * z,
        0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z,
    ]
    .map(|c| c.max(0.))
}

/// Mean skin colours, CIELAB under D65 with shine included. The groups of Xiao et al. (2017,
/// doi 10.1111/srt.12295, 960 people) and Wang et al. (2015, Color and Imaging Conference 23,
/// 188 people) frame them. Light lies within 0.7 standard deviations of the Caucasian mean, Warm
/// between the Thai and the South Asian mean, Deep on the African mean. Brown is halfway between
/// the last two.
pub(super) fn tone(tone: Tone) -> Point {
    match tone {
        Tone::Light => [64., 9., 15.],
        Tone::Warm => [58., 10.5, 19.5],
        Tone::Brown => [48., 11.2, 17.7],
        Tone::Deep => [38.5, 10.6, 14.4],
    }
}

/// What the pore tile and the skin sheet leave of the colour below them, on average.
pub(super) fn texture() -> f64 {
    linear([super::atlas::EVEN; 3])[0]
}

/// The tone for which the marks of the face were drawn. Others take the same share.
const DRAWN: Point = [248., 197., 166.];

/// Rest height in mm above the eye pivot. Use the same arch to place
/// follicles and the roots of the projecting brow hairs.
///
/// Over the pupil the lower edge of the brow clears the upper lid by about 9 mm in men and 11 in
/// women, and by 0.03 mm more each year (van den Bosch et al. 1999). The ends are drawn by eye.
pub(super) fn brow_line(x: f64, arch: f64, rise: f64) -> f64 {
    let r = x.abs();
    let side = x.signum();
    12.6 + rise + 3.74 * bell(r, 34.9 + side, 19.8) - 0.21 * (r - 44.).max(0.)
        + 0.61 * side
        + arch * (1.87 * bell(r, 43., 11.) + 1.6)
}

pub(super) fn brow_lift(body: &Body) -> f64 {
    let r = &body.person().request;
    f64::from(r.sex == Sex::Female) * smooth(r.age_years, 7., 18.)
}

/// Rise of the brows with age in mm. The fitted head itself loses a little of it.
pub(super) fn brow_rise(body: &Body) -> f64 {
    0.042 * (body.person().request.age_years.clamp(18., 85.) - 45.)
}

/// Share of the red of the lips at a point, `d` above the line between them.
pub(super) fn lip([x, y, _]: Point, d: f64) -> f64 {
    let r = x.abs();
    let h = smooth(r, 30.4, 10.).powf(0.6);
    let feather = if d >= 0. {
        5.7 + 0.8 * bell(r, 8., 6.)
    } else {
        7.0 - 0.33 * bell(x, 0., 3.)
    };
    smooth(d.abs(), feather * h + 1.28, (feather * h - 0.84).max(0.))
        * smooth(r, 28.6, 22.4)
        * smooth(y, -26., -72.)
}

/// Where a man's beard grows.
pub(super) fn beard([x, y, z]: Point, lip: f64) -> f64 {
    let r = x.abs();
    let mustache = smooth(r, 32., 18.) * bell(z, 1629.1, 5.87) * (1. - 0.51 * bell(x, 0., 5.));
    (mustache
        + smooth(z, 1614. + 0.33 * r, 1596. + 0.33 * r) * smooth(z, 1558., 1580.)
        + bell(r, 58., 14.) * bell(z, 1627., 24.))
        * smooth(y, 26., -60.)
        * (1. - lip)
}

pub(super) struct Skin {
    head: Point,
    body: Point,
    lip: Point,
    beard: f64,
    age: f64,
    young: f64,
    arch: f64,
    rise: f64,
}

/// Rest-space enamel. The thin edge transmits more of the dark mouth
/// behind it. A narrow lighter rim follows the cut edge. Warm dentine
/// shows more clearly towards the neck and on the canines.
fn enamel(upper: bool, premolar: bool, [x, y, z]: Point, age: f64) -> Point {
    let r = x.abs();
    // A premolar overlaps the canine in frontal projection. Follow
    // the tangent of its own arch around the corner of the mouth.
    let (edge, width, centre, canine) = if premolar {
        if upper {
            (1616.46, 2.859, 20.46, 0.76)
        } else {
            (1614.58, 2.607, 18.392, 0.76)
        }
    } else if upper {
        if r < 8.335 {
            (1615.13, 4.15, 4.17, 0.)
        } else if r < 14.49 {
            (1616.07, 3.06, 11.41, 0.)
        } else {
            (1615.48, 2.3, 16.82, 1.)
        }
    } else if r < 5.53 {
        (1614.86, 2.75, 2.77, 0.)
    } else if r < 11.28 {
        (1614.55, 2.85, 8.4, 0.)
    } else {
        (1614.91, 2.59, 13.89, 1.)
    };
    let axis = if upper { 1. } else { -1. };
    let u = if premolar {
        let origin = if upper { -72.16 } else { -68.927 };
        (0.6 * (r - centre) + 0.8 * (y - origin)) / width
    } else {
        (r - centre) / width
    };
    let t = axis * (z - edge);
    let rim = bell(t, 0.09, 0.18);
    let lobe = (0.48 + 0.24 * u) * (9.7 * u + 0.37 * x.signum()).cos();
    let thin = smooth(t, 2.5 + lobe, 0.22) * (1. - 0.39 * canine);
    let neck = smooth(t, 3.2, if upper { 10. } else { 6. });
    // The three lobes behind the blade show through its thinner
    // enamel. Continue the cooler edge around both line angles.
    let blade = smooth(t, 3.8, 0.9) * (1. - canine);
    let veil = blade * (smooth(u.abs(), 0.46, 0.91) + 0.57 * lobe);
    let lab = [
        79.8 - 5.7 * canine - 5.5 * age - 9.1 * thin + 5.3 * rim - 7. * neck - 3.6 * veil,
        0.35 + 0.7 * canine + 2.2 * neck + age - 1.1 * thin,
        15.6 + 5.3 * canine + 5.9 * age + 4.4 * neck - 11.1 * thin - 4.1 * veil,
    ];
    let depth = if upper { 0.91 } else { 0.72 };
    let shade = depth
        * (1. - 0.47 * smooth(r, 5., 19.))
        * (1. - 0.37 * neck)
        * (1. - 0.19 * smooth(u.abs(), 0.83, 1.));
    mul(measured(lab), shade)
}

/// Colour on the *skin* side of each margin. Measure from the same resting
/// curve that moves the lids. The thin vascular lining turns out towards
/// the roots, which break into small groups along the outer bank. Scale
/// the local reflectance so skin variation continues across the roll.
fn lash_bank(surface: Point, x: f64, y: f64, u: f64, v: f64) -> Point {
    if y >= -44. || u.abs() >= 13. || v.abs() >= 9. {
        return surface;
    }
    let [top, bottom] = lid_margins(u, x.signum());
    let upper = v - top > bottom - v;
    let d = if upper { v - top } else { bottom - v };
    let bank = smooth(y, -44., -66.)
        * smooth(u, -12.4, -8.3)
        * smooth(u, 12.4, 9.6)
        * smooth(d, -0.46, -0.04);
    let scatter = noise(1.54 * x, 0.79 * v, 2048);
    let clump = noise(0.59 * x, v, 2048);
    let lining = bank * bell(d, 0.19 + 0.04 * scatter, 0.24 + 0.05 * clump);
    let field = bell(d, 0.72 + 0.12 * scatter, 0.45 + 0.08 * clump);
    let roots = field * (1. + 0.22 * clump + 0.32 * scatter);
    let pigment = if upper { 0.49 } else { 0.15 };
    let shade = bank * (pigment * roots + 0.09 * bell(d, 0.7, 1.2));
    let absorption = [0.16, 0.36, 0.23];
    std::array::from_fn(|k| surface[k] * (1. - lining * absorption[k]) * (1. - shade))
}

impl Skin {
    pub(super) fn new(b: &Body) -> Self {
        let [l, red, yellow] = tone(b.appearance().tone);
        // The face holds more blood than the rest. Forehead and cheek measure 2.7 redder than the
        // mean of the person, the back of the hand 1.6 and the inner arm 3.4 less red.
        let part = |light: f64, blood: f64| {
            let lab = [l + light, red + blood * l / 60., yellow];
            display(mul(measured(lab), 1. / texture()))
        };
        let (head, body) = (part(-1., 2.5), part(1., -2.2));
        // Lips against the skin around them.
        let lip = match b.appearance().tone {
            Tone::Light => [0.86, 0.66, 0.74],
            Tone::Warm => [0.87, 0.68, 0.76],
            Tone::Brown => [0.91, 0.77, 0.92],
            Tone::Deep => [1.01, 0.9, 1.14],
        };
        let lip = std::array::from_fn(|k| lip[k] * head[k]);
        let r = &b.person().request;
        Self {
            head,
            body,
            lip,
            beard: f64::from(r.sex == Sex::Male) * smooth(r.age_years, 17., 28.),
            age: smooth(r.age_years, 20., 78.),
            young: smooth(r.age_years, 20., 4.),
            arch: brow_lift(b),
            rise: brow_rise(b),
        }
    }
    /// Follicle pigment in the two supraorbital ridges, in material
    /// coordinates. This affects the skin only. It has no projecting
    /// fibres or silhouette and is independent of any hair attachment.
    fn brow(&self, x: f64, v: f64) -> f64 {
        let r = x.abs();
        if !(9.0..58.).contains(&r) || !(4.0..30.).contains(&v) {
            return 0.;
        }
        let scatter = noise(x * 0.53, v * 0.84, 2048);
        let d = v - brow_line(x, self.arch, self.rise) - scatter * 0.59;
        let radius = 1.16 + 2.18 * bell(r, 23., 15.) + 1.46 * bell(r, 38., 11.);
        // At the inner end fibres rise steeply. Their slope decreases
        // continuously across the arch, then falls towards the temple.
        let curve = v + 0.0204 * (r - 35.7).powi(2);
        let field = noise(0.29 * x, 1.55 * curve, 2048);
        let root = 0.80 + 0.24 * field + 0.13 * scatter;
        let breadth = bell(d, 0., radius * (1. - 0.27 * self.arch - 0.18 * self.young))
            * (0.83 + 0.17 * bell(d, -1.36, 2.44));
        let length = smooth(r + 0.33 * d, 13.2, 20.1) * smooth(r, 52.1, 40.5);
        (root * breadth * length * (0.86 - 0.19 * self.age - 0.38 * self.young)).clamp(0., 0.91)
    }

    pub(super) fn at(&self, kind: Surface, [x, y, z]: Point, mark: Landmark) -> Point {
        let r = x.abs();
        let u = r - 32.1;
        let v = z - 1688.3;
        let front = smooth(y, -26., -72.);
        if kind == Surface::Globe {
            let lid_shadow = smooth(mark.height_mm, -3.7, 0.3);
            let edge = smooth(u.abs(), 5., 13.);
            return mul(
                [1. - 0.18 * edge, 1. - 0.38 * edge, 1. - 0.41 * edge],
                0.95 - 0.45 * lid_shadow,
            );
        }
        if matches!(kind, Surface::Caruncle | Surface::Tear) {
            // The thin return shows more of the white. The deeper, more
            // vascular mound shares some of the person's mucosal colour.
            let lining = mix([0.43, 0.154, 0.126], linear(self.lip), 0.34);
            // Anisotropic spacing on the moist lining, in millimetres.
            let vessel = noise(x / 0.32, v / 0.58, 2048);
            if kind == Surface::Caruncle {
                let thin = smooth(u + 0.22 * (v + 1.81), -10.79, -9.59);
                let root = bell(u + 0.18 * (v + 1.97), -10.67, 0.47) * bell(v, -2., 0.74);
                let damp = mix(lining, [0.47, 0.296, 0.251], 0.84 * thin);
                return mul(damp, 0.98 + 0.10 * vessel - 0.19 * root);
            }
            // The meniscus reflects the lamp. Approximate the colour
            // seen through it from the lining and neighbouring sclera.
            let [a, b] = lid_margins(u, x.signum());
            let upper = v - a > b - v;
            let depth = if upper { a - v } else { v - b };
            let white = smooth(depth, -0.03, 0.19) * (1. - 0.35 * smooth(u.abs(), 6.6, 10.));
            let damp = mix(lining, [0.49, 0.411, 0.372], white * 0.63);
            return mul(
                damp,
                (if upper { 0.37 } else { 0.78 }) * (1. + 0.08 * vessel),
            );
        }
        if let Surface::Crown { upper, premolar } = kind {
            return enamel(upper, premolar, [x, y, z], self.age);
        }
        // The body below the neck has a point of its mesh every 7 mm. Smaller patches would
        // smear along the edges there. The skin texture carries them instead.
        let coarse = smooth(z, 1535., 1480.);
        let map = |k: f64| 1.12 * patches([x, y, z], k) * (1. - coarse * smooth(7. * k, 0.4, 1.1));
        let field = (6.7 * map(0.086) + 5.2 * map(0.19) + 4.8 * map(0.49) + 2.9 * map(1.03))
            * (1. - 0.49 * self.young - 0.13 * self.arch);
        let base = mix(self.body, self.head, smooth(z, 1470., 1590.));
        // The pinna and cheek share pigment. A faint flush stays on
        // the outer rim. The bowl shades itself under the actual lights.
        let rim = smooth(r, 69., 83.)
            * smooth(y, -4., 14.)
            * smooth(y, 46., 35.)
            * smooth((z - 1668.).abs(), 37., 26.);
        let chin = bell(r, 10., 40.) * bell(z, 1586., 17.);
        let cheek = bell(r, 42., 23.) * bell(z, 1653. + 0.26 * r, 18.);
        let nose = bell(r, 6., 14.8) * bell(z, 1646., 16.);
        let under = bell(u, 0., 19.)
            * bell(v, -8. + 0.08 * u, 6.)
            * (1. - 0.65 * self.young - 0.27 * self.arch);
        let orbital = bell(u, 0., 20.35) * bell(v, 2., 9.);
        let lid = bell(v, 0.07 * u, 4.2) * bell(u, 1., 15.);
        let blush = (0.76 * cheek
            + 0.85 * nose
            + 0.35 * chin
            + 0.27 * under
            + 0.65 * lid
            + 0.14 * map(0.161))
            * front;
        let d = mark.height_mm;
        let lip = lip([x, y, z], d);
        let seam = bell(d, 0., 0.64) * smooth(r, 26., 20.) * front;
        // The hairs themselves are painted on the sheet. This is what they shade.
        let beard = 0.35 * self.beard * beard([x, y, z], lip);
        // Pigment hides the blood below it.
        let blush = 0.7 * blush * (self.head[1] / 145.).min(1.);
        let mottled = [field, field * 1.19, field * 1.17];
        let marks = [
            4.6 * blush - 15. * under * front - 22. * beard,
            -4.2 * rim - 17.3 * blush - 12. * under * front - 11.3 * beard,
            -2.8 * rim - 9.1 * blush - 4.1 * under * front - 2.9 * beard,
        ];
        let skin = std::array::from_fn(|k| base[k] * (1. + (mottled[k] + marks[k]) / DRAWN[k]));
        let relief = field * 1.28 + 8. * bell(d, -3.7, 1.78) - 15. * smooth(d, 0., 4.);
        let lips = self.lip.map(|c| c * (1. + relief / 150.));
        let occlusion = 1.
            - front
                * (1. - 0.48 * self.young - 0.19 * self.arch)
                * (0.21 * orbital
                    + 0.19 * bell(u, 0., 16.) * bell(v, 4., 4.)
                    + 0.23 * bell(x, 0., 18.) * bell(z, 1638.8, 4.)
                    + 0.25 * bell(r, 26., 3.6) * bell(d, 0., 2.77));
        let oral = smooth(z, 1632., 1629.) * mark.recess;
        let nasal = mark.recess - oral;
        let shadow = (1. - 0.69 * seam) * (1. - 0.993 * smooth(nasal, 0., 0.43)) * occlusion;
        let pigment = mix(skin, lips, lip * (0.94 - 0.19 * self.beard));
        let follicles = self.brow(x, v) * smooth(y, -33., -62.);
        let surface = mul(linear(mix(pigment, [51., 36., 29.], follicles)), shadow);
        let surface = lash_bank(surface, x, y, u, v);
        if oral == 0. {
            return surface;
        }
        // The floor of the mouth sits behind the lower incisors. Its
        // crest faces the opening. Give it its own vascular colour and
        // let the sides and rear of the cavity fall back into shadow.
        let inside = smooth(y, -85., -76.);
        let cavity = smooth(y, -91., -63.);
        let lining = mix([125., 60., 61.], [74., 25., 30.], cavity);
        let floor = inside
            * smooth(r, 17.5, 9.2)
            * smooth(d, 6., 2.7)
            * smooth(d, -12., -6.)
            * smooth(y, -57.5, -67.);
        let rose = 11. * map(0.8) + 6. * map(1.35) - 10. * bell(x, 0.32, 0.94);
        let mucosa = mix(lining, [167. + rose, 70. + rose, 78. + rose], floor);
        let lining = mul(linear(mucosa), 1. - 0.27 * cavity);
        mix(surface, lining, smooth(oral, 0., 0.89))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Appearance, parse};

    fn skin(tone: Tone) -> Skin {
        let body = Body::fit(&parse("68y man 172cm 70kg").unwrap()).unwrap();
        Skin::new(&body.with_appearance(Appearance {
            tone,
            ..Appearance::default()
        }))
    }
    const PLAIN: Landmark = Landmark {
        height_mm: -20.,
        recess: 0.,
    };

    #[test]
    fn the_lash_banks_follow_each_rolled_lid_and_the_local_skin() {
        let light = [0.6, 0.4, 0.3];
        for side in [-1., 1.] {
            for u in [-8., -4., 0., 4., 8.] {
                let x = side * (32.1 + u);
                let [top, bottom] = lid_margins(u, side);
                let at = |v| lash_bank(light, x, -72., u, v);
                let root = at(top + 0.72);
                let rim = at(bottom - 0.19);
                assert!(root[0] < 0.8 * light[0]);
                assert!(rim[1] / rim[0] < 0.8 * light[1] / light[0]);
                assert_eq!(at((top + bottom) * 0.5), light);
                assert_eq!(lash_bank(light, x, 42., u, top), light);
                for i in -5..32 {
                    let v = top + f64::from(i) / 10.;
                    let dark = lash_bank(mul(light, 0.25), x, -72., u, v);
                    assert_eq!(dark, mul(at(v), 0.25));
                    assert!(dark.iter().all(|c| *c > 0.));
                }
            }
        }
    }

    #[test]
    fn premolars_have_their_own_enamel_coordinates() {
        for (name, upper) in [("upper_4_R", true), ("lower_4_L", false)] {
            let kind = Surface::for_name(name);
            assert_eq!(
                kind,
                Surface::Crown {
                    upper,
                    premolar: true
                }
            );
            assert_eq!(kind.material(), Surface::for_name("upper_3_R").material());
            assert_ne!(kind, Surface::for_name(&name.replace('4', "3")));
        }
        let middle = enamel(true, true, [20.46, -72.16, 1619.], 0.);
        assert_eq!(middle, enamel(true, true, [-20.46, -72.16, 1619.], 0.));
        assert!(middle[1] > enamel(true, true, [20.46, -72.16, 1624.], 0.)[1]);
    }

    #[test]
    fn enamel_changes_at_the_edge_and_along_the_arch() {
        for side in [-1., 1.] {
            let at = |x, z| enamel(true, false, [side * x, -85., z], 0.);
            let edge = at(4.1, 1615.75);
            let middle = at(4.1, 1619.);
            let canine = at(16.8, 1619.);
            assert!(edge[1] < middle[1] && canine[1] < middle[1]);
            assert!(edge[2] / edge[0] > middle[2] / middle[0]);
            assert!(canine[2] / canine[0] < middle[2] / middle[0]);
            let lower = |z| enamel(false, false, [side * 2.77, -80., z], 0.);
            assert!(lower(1614.3)[1] < lower(1611.)[1]);
        }
    }

    /// The body has a point about every 7 mm. Colour between two points must follow from them,
    /// or it smears along the mesh.
    #[test]
    fn body_colour_survives_the_spacing_of_its_mesh() {
        let skin = skin(Tone::Warm);
        let green = |x: f64, z: f64| skin.at(Surface::Face, [x, -110., z], PLAIN)[1];
        let (mut lost, mut kept) = (0., 0.);
        for i in 0..40 {
            for j in 0..40 {
                let (x, z) = (4. * f64::from(i) - 80., 1100. + 5. * f64::from(j));
                let ends = [green(x - 3.5, z), green(x + 3.5, z)];
                lost += (green(x, z) - (ends[0] + ends[1]) / 2.).powi(2);
                kept += (green(x, z) - green(x + 25., z + 25.)).powi(2);
            }
        }
        assert!(kept > 0. && lost < 0.03 * kept, "{lost} of {kept}");
    }

    #[test]
    fn blood_shows_less_through_darker_skin() {
        let red = |tone| {
            let skin = skin(tone);
            let share = |p: Point| {
                let c = skin.at(Surface::Face, p, PLAIN);
                c[0] / c[1]
            };
            // Cheek against forehead.
            share([42., -90., 1664.]) / share([42., -90., 1740.])
        };
        assert!(red(Tone::Light) > 1.05);
        let shown = |tone| red(tone) - 1.;
        assert!(
            shown(Tone::Deep) < 1.5 * shown(Tone::Light),
            "{}",
            shown(Tone::Deep)
        );
    }
}
