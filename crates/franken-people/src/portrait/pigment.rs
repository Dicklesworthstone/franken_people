//! Anatomical colour and microrelief coordinates evaluated in the rest section,
//! before joint deformation. Values passed to COLOR_0 are linear RGB.
use super::micro::{TILE_MM, bell, noise};
use crate::{
    Body, Point, Sex, Tone,
    math::{mix, mul},
    shape::smooth,
};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Surface {
    Face,
    Ear,
    Globe,
    Caruncle,
    Tear,
}
impl Surface {
    pub(super) fn for_name(name: &str) -> Self {
        match name.split('_').next() {
            Some("globe") => Self::Globe,
            Some("corner") => Self::Caruncle,
            Some("tear" | "film") => Self::Tear,
            Some("pinna") => Self::Ear,
            _ => Self::Face,
        }
    }
    pub(super) fn material(self) -> usize {
        match self {
            Self::Face | Self::Ear => 0,
            Self::Globe => 1,
            Self::Caruncle => 2,
            Self::Tear => 3,
        }
    }
}

pub(super) const WRAPS: f64 = 16.;

pub(super) fn uv(kind: Surface, [x, y, z]: Point) -> [f64; 2] {
    match kind {
        Surface::Globe => [
            0.5 + (x - 32.1 * x.signum()) / 32.,
            0.5 - (z - 1683.85) / 32.,
        ],
        Surface::Ear => [y / TILE_MM, -z / TILE_MM],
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

pub(super) struct Skin {
    base: Point,
    lip: Point,
    beard: f64,
    age: f64,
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
        }
    }
    pub(super) fn at(&self, kind: Surface, [x, y, z]: Point) -> Point {
        let r = x.abs();
        let u = r - 32.1;
        let v = z - 1683.3;
        let front = smooth(y, -26., -72.);
        if kind == Surface::Globe {
            let top =
                4.75 * (1. - (u / 14.4).powi(2)).max(0.).powf(0.78) * (1. - 0.016 * u) + 0.075 * u;
            let lid_shadow = smooth(v, top - 5.8, top + 0.3);
            let edge = smooth(u.abs(), 5., 13.);
            return mul(
                [1. - 0.18 * edge, 1. - 0.38 * edge, 1. - 0.41 * edge],
                0.95 - 0.60 * lid_shadow,
            );
        }
        if matches!(kind, Surface::Caruncle | Surface::Tear) {
            return [1.; 3];
        }
        let map = |k: f64| noise((x + 0.46 * y) * k, (z + 0.28 * y) * k, 2048);
        let field = 7.3 * map(0.086) + 5.2 * map(0.19) + 5.3 * map(0.49) + 3.1 * map(1.03);
        let [b0, b1, b2] = self.base;
        let mottled = [b0 + field, b1 + field * 1.19, b2 + field * 1.17];
        if kind == Surface::Ear {
            let depth = bell(y, 11., 7.5) * bell(z, 1666., 10.2);
            let fold = bell(y, 26., 3.6) * bell(z, 1674., 17.);
            let helix = bell(y, 13., 9.) * bell(z, 1661., 5.4);
            let skin = [mottled[0], mottled[1] * 0.86, mottled[2] * 0.86];
            return mul(linear(skin), 1. - 0.53 * depth - 0.21 * fold - 0.31 * helix);
        }
        let chin = bell(r, 10., 40.) * bell(z, 1586., 17.);
        let cheek = bell(r, 42., 23.) * bell(z, 1653. + 0.26 * r, 18.);
        let nose = bell(r, 6., 14.8) * bell(z, 1646., 16.);
        let under = bell(u, 0., 19.) * bell(v, -8. + 0.08 * u, 6.);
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
            * (0.18 + 0.42 * self.age)
            * (cheek + 0.47 * nose + 0.43)
            * front;
        let vermilion = 1613.65 + 0.71 * bell(r, 6.3, 4.9) - 0.33 * bell(x, 0., 4.)
            + 0.53 * bell(r, 24., 6.)
            - 0.022 * x;
        let d = z - vermilion;
        let h = smooth(r, 28., 7.);
        let feather = if d >= 0. {
            5.13 + 1.65 * bell(r, 6., 4.)
        } else {
            7.31 - 0.62 * bell(x, 0., 3.)
        };
        let lip = smooth(d.abs(), feather * h + 1.28, (feather * h - 0.84).max(0.))
            * smooth(r, 27., 20.)
            * front;
        let seam = bell(d, 0., 0.75) * smooth(r, 27., 20.) * front;
        let mustache = smooth(r, 32., 18.) * bell(z, 1624.22, 5.87) * (1. - 0.51 * bell(x, 0., 5.));
        let beard = (mustache
            + smooth(z, 1614. + 0.33 * r, 1596. + 0.33 * r) * smooth(z, 1558., 1580.)
            + bell(r, 58., 14.) * bell(z, 1627., 24.))
            * smooth(y, 26., -60.)
            * (1. - lip)
            * self.beard;
        let skin = [
            mottled[0] + 4.6 * blush - 15. * under * front - 22. * beard,
            mottled[1] - 17.3 * blush - 16. * under * front - 11.3 * beard,
            mottled[2] - 9.1 * blush - 5.3 * under * front - 2.9 * beard,
        ];
        let lips = self
            .lip
            .map(|c| c + field * 1.28 + 8. * bell(d, -3.7, 1.78) - 15. * smooth(d, 0., 4.));
        let occlusion = 1.
            - front
                * (0.33 * orbital
                    + 0.24 * bell(u, 0., 16.) * bell(v, 4., 4.)
                    + 0.23 * bell(x, 0., 18.) * bell(z, 1632.8, 4.)
                    + 0.25 * bell(r, 26., 3.6) * bell(z, 1613., 2.77));
        let pit = bell(r, 9.83, 3.73) * bell(z, 1636.7 + 0.38 * (r - 10.), 2.13) * front;
        let shadow = (1. - 0.91 * seam)
            * (1. - 0.996 * smooth(pit, 0.09, 0.81))
            * (1. - freckle.clamp(0., 0.65))
            * occlusion;
        mul(linear(mix(skin, lips, lip)), shadow)
    }
}
