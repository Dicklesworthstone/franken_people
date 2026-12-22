//! Anatomical colour and microrelief coordinates evaluated in the rest section,
//! before joint deformation. Values passed to COLOR_0 are linear RGB.
use super::micro::{TILE_MM, bell, noise};
use super::pack::Landmark;
use crate::{
    Body, Point, Sex, Tone,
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
    UpperCrown,
    LowerCrown,
}
impl Surface {
    pub(super) fn for_name(name: &str) -> Self {
        match name.split('_').next() {
            Some("globe") => Self::Globe,
            Some("corner") => Self::Caruncle,
            Some("tear" | "film") => Self::Tear,
            Some("upper") => Self::UpperCrown,
            Some("lower") => Self::LowerCrown,
            _ => Self::Face,
        }
    }
    pub(super) fn material(self) -> usize {
        match self {
            Self::Face => 0,
            Self::Globe => 1,
            Self::Caruncle => 2,
            Self::Tear => 3,
            Self::UpperCrown | Self::LowerCrown => 4,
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

/// Rest height in mm above the eye pivot. Use the same arch to place
/// follicles and the roots of the projecting brow hairs.
pub(super) fn brow_line(x: f64, arch: f64) -> f64 {
    let r = x.abs();
    let side = x.signum();
    8.45 + 3.74 * bell(r, 34.9 + side, 19.8) - 0.21 * (r - 43.).max(0.)
        + 0.61 * side
        + arch * (1.87 * bell(r, 41., 11.) + 1.47)
}

pub(super) fn brow_lift(body: &Body) -> f64 {
    let r = &body.person().request;
    f64::from(r.sex == Sex::Female) * smooth(r.age_years, 7., 18.)
}

pub(super) struct Skin {
    base: Point,
    lip: Point,
    beard: f64,
    age: f64,
    young: f64,
    arch: f64,
}

impl Skin {
    pub(super) fn new(b: &Body) -> Self {
        let (base, lip) = match b.appearance().tone {
            Tone::Light => ([248., 197., 166.], [209., 126., 119.]),
            Tone::Warm => ([225., 164., 126.], [194., 109., 95.]),
            Tone::Brown => ([169., 108., 73.], [152., 81., 69.]),
            Tone::Deep => ([111., 67., 49.], [113., 61., 60.]),
        };
        let r = &b.person().request;
        Self {
            base,
            lip,
            beard: f64::from(r.sex == Sex::Male) * smooth(r.age_years, 17., 28.),
            age: smooth(r.age_years, 20., 78.),
            young: smooth(r.age_years, 20., 4.),
            arch: brow_lift(b),
        }
    }
    /// Follicle pigment in the two supraorbital ridges, in material
    /// coordinates. This affects the skin only. It has no projecting
    /// fibres or silhouette and is independent of any hair attachment.
    fn brow(&self, x: f64, v: f64) -> f64 {
        let r = x.abs();
        if !(9.0..58.).contains(&r) || !(1.0..24.).contains(&v) {
            return 0.;
        }
        let scatter = noise(x * 0.53, v * 0.84, 2048);
        let d = v - brow_line(x, self.arch) - scatter * 0.59;
        let radius = 1.77 + 2.05 * bell(r, 23., 16.) + 1.62 * bell(r, 39., 13.);
        // At the inner end fibres rise steeply. Their slope decreases
        // continuously across the arch, then falls towards the temple.
        let curve = v + 0.0204 * (r - 35.7).powi(2);
        let field = noise(0.29 * x, 1.55 * curve, 2048);
        let root = 0.80 + 0.24 * field + 0.13 * scatter;
        let breadth = bell(d, 0., radius * (1. - 0.27 * self.arch - 0.18 * self.young))
            * (0.83 + 0.17 * bell(d, -1.36, 2.44));
        let length = smooth(r + 0.56 * d, 10.8, 18.7) * smooth(r, 57.7, 44.4);
        (root * breadth * length * (1.05 - 0.22 * self.age - 0.44 * self.young)).clamp(0., 0.91)
    }

    pub(super) fn at(&self, kind: Surface, [x, y, z]: Point, mark: Landmark) -> Point {
        let r = x.abs();
        let u = r - 32.1;
        let v = z - 1688.3;
        let front = smooth(y, -26., -72.);
        if kind == Surface::Globe {
            let lid_shadow = smooth(mark.height_mm, -5.8, 0.3);
            let edge = smooth(u.abs(), 5., 13.);
            return mul(
                [1. - 0.18 * edge, 1. - 0.38 * edge, 1. - 0.41 * edge],
                0.93 - 0.66 * lid_shadow,
            );
        }
        if matches!(kind, Surface::Caruncle | Surface::Tear) {
            return [1.; 3];
        }
        if matches!(kind, Surface::UpperCrown | Surface::LowerCrown) {
            let (at_edge, light) = if kind == Surface::UpperCrown {
                (smooth(z, 1626., 1618.), 0.45)
            } else {
                (smooth(z, 1609., 1616.), 0.34)
            };
            let shade = (0.24 + 0.76 * at_edge) * (1. - 0.69 * smooth(r, 3., 19.)) * light;
            return mul(
                linear([239., 222. + 8. * at_edge, 186. + 29. * at_edge]),
                shade,
            );
        }
        // Vary the projection so the profile and back of the head have
        // the same scale of mottling as the frontal plane.
        let map = |k: f64| {
            let a = noise((x + 0.46 * y) * k, (z + 0.28 * y) * k, 2048);
            let b = noise((y - 0.42 * x) * k, (z - 0.34 * x) * k, 2048);
            let c = noise((x - 0.14 * z) * k, (y + 0.31 * z) * k, 2048);
            0.66 * a + 0.58 * b + 0.39 * c
        };
        let field = (6.7 * map(0.086) + 5.2 * map(0.19) + 4.8 * map(0.49) + 2.9 * map(1.03))
            * (1. - 0.49 * self.young - 0.13 * self.arch);
        let [b0, b1, b2] = self.base;
        let mottled = [b0 + field, b1 + field * 1.19, b2 + field * 1.17];
        let ear = smooth(r, 53., 71.)
            * smooth(y, -7., 8.)
            * smooth(y, 46., 31.)
            * smooth((z - 1668.).abs(), 40., 22.);
        let concha = bell(y, 11., 7.5) * bell(z, 1666., 10.2);
        let fold = bell(y, 26., 3.6) * bell(z, 1674., 17.);
        let helix = bell(y, 13., 9.) * bell(z, 1661., 5.4);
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
        let freckle = (smooth(map(0.66), 0.55, 0.94) + smooth(map(1.3), 0.68, 0.99))
            * (0.12 + 0.35 * self.age)
            * (cheek + 0.47 * nose + 0.43)
            * front;
        let d = mark.height_mm;
        let h = smooth(r, 29.6, 10.).powf(0.66);
        let feather = if d >= 0. {
            3.51 + 0.64 * bell(r, 8., 6.)
        } else {
            7.64 - 0.33 * bell(x, 0., 3.)
        };
        let lip = smooth(d.abs(), feather * h + 1.28, (feather * h - 0.84).max(0.))
            * smooth(r, 27., 20.)
            * front;
        let seam = bell(d, 0., 0.75) * smooth(r, 27., 20.) * front;
        let mustache = smooth(r, 32., 18.) * bell(z, 1629.1, 5.87) * (1. - 0.51 * bell(x, 0., 5.));
        let beard = (mustache
            + smooth(z, 1614. + 0.33 * r, 1596. + 0.33 * r) * smooth(z, 1558., 1580.)
            + bell(r, 58., 14.) * bell(z, 1627., 24.))
            * smooth(y, 26., -60.)
            * (1. - lip)
            * self.beard;
        let skin = [
            mottled[0] + 4.6 * blush - 15. * under * front - 22. * beard,
            mottled[1] * (1. - 0.087 * ear) - 17.3 * blush - 12. * under * front - 11.3 * beard,
            mottled[2] * (1. - 0.092 * ear) - 9.1 * blush - 4.1 * under * front - 2.9 * beard,
        ];
        let lips = self
            .lip
            .map(|c| c + field * 1.28 + 8. * bell(d, -3.7, 1.78) - 15. * smooth(d, 0., 4.));
        let occlusion = 1.
            - front
                * (1. - 0.48 * self.young - 0.19 * self.arch)
                * (0.21 * orbital
                    + 0.19 * bell(u, 0., 16.) * bell(v, 4., 4.)
                    + 0.23 * bell(x, 0., 18.) * bell(z, 1638.8, 4.)
                    + 0.25 * bell(r, 26., 3.6) * bell(d, 0., 2.77));
        let oral = smooth(z, 1632., 1629.) * mark.recess;
        let nasal = mark.recess - oral;
        let shadow = (1. - 0.82 * seam)
            * (1. - 0.993 * smooth(nasal, 0., 0.32))
            * (1. - ear * (0.54 * concha + 0.19 * fold + 0.27 * helix))
            * (1. - freckle.clamp(0., 0.38))
            * occlusion;
        let pigment = mix(skin, lips, lip * (0.94 - 0.19 * self.beard));
        let follicles = self.brow(x, v) * smooth(y, -33., -62.);
        let surface = mul(linear(mix(pigment, [51., 36., 29.], follicles)), shadow);
        if oral == 0. {
            return surface;
        }
        let cavity = smooth(y, -93., -68.);
        let mucosa = mix([115., 42., 38.], [23., 3., 8.], cavity);
        mix(surface, linear(mucosa), smooth(oral, 0., 0.79))
    }
}
