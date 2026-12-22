//! Original, periodic microrelief in millimetres and iris fibre coordinates.
//! No sampled images or external files. All colours written to PNG use sRGB.
use crate::{Error, Point, Result, Tone, math::unit, shape::smooth};
use std::f64::consts::TAU;

fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9e3779b1) ^ (y as u32).wrapping_mul(0xbd4c8f1b);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846ca68b);
    h ^ (h >> 16)
}
pub(super) fn grain(x: i32, y: i32) -> f64 {
    f64::from(hash(x, y)) / f64::from(u32::MAX)
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + t * (b - a)
}

pub(super) fn noise(x: f64, y: f64, period: i32) -> f64 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let a = smooth(x - x.floor(), 0., 1.);
    let b = smooth(y - y.floor(), 0., 1.);
    let g = |i: i32, j: i32| grain(i.rem_euclid(period), j.rem_euclid(period));
    let h = |k| mix(g(ix, k), g(ix + 1, k), a);
    mix(h(iy), h(iy + 1), b) * 2. - 1.
}
/// The same in space, for patches of one size on skin that faces any way.
pub(super) fn patches(p: Point, k: f64) -> f64 {
    let q = p.map(|x| x * k);
    let level = |z: i32| {
        // Each level is a field of its own.
        noise(
            q[0] + 57. * f64::from(z),
            q[1] - 91. * f64::from(z),
            1 << 20,
        )
    };
    let z = q[2].floor();
    mix(
        level(z as i32),
        level(z as i32 + 1),
        smooth(q[2] - z, 0., 1.),
    )
}
pub(super) fn bell(a: f64, c: f64, width: f64) -> f64 {
    let r = (a - c) / width;
    (-r * r).exp()
}

pub(super) const TILE_MM: f64 = 32.;
const EDGE: usize = 512;

/// Distinct oil openings, furrows and shallow epidermal ridges. Eight
/// neighbours supply a consistent field through the repeat boundary.
fn height(u: f64, v: f64) -> f64 {
    let field = |n: i32| noise(u * f64::from(n), v * f64::from(n), n);
    let scale = 84;
    let x = u * f64::from(scale);
    let y = v * f64::from(scale);
    let mut h = 0.;
    let mut closest = 9.;
    let mut other = 9.;
    for i in (x.floor() as i32 - 1)..=(x.floor() as i32 + 1) {
        for j in (y.floor() as i32 - 1)..=(y.floor() as i32 + 1) {
            let a = i.rem_euclid(scale);
            let b = j.rem_euclid(scale);
            let dx = x - f64::from(i) - 0.11 - 0.78 * grain(a, b);
            let dy = y - f64::from(j) - 0.11 - 0.78 * grain(a + 97, b);
            let d = (dx * dx + dy * dy).sqrt();
            if d < closest {
                other = closest;
                closest = d;
            } else if d < other {
                other = d;
            }
            if d < 0.56 {
                let size = grain(a, b + 116);
                let r = d / (0.114 + 0.148 * size);
                h += (0.006 * bell(r, 1.26, 0.52) - 0.034 * bell(r, 0., 0.76))
                    * (0.24 + 0.76 * size);
            }
        }
    }
    h - 0.006 * bell(other - closest, 0., 0.136)
        + 0.006 * field(28)
        + 0.0035 * field(120)
        + 0.0021 * field(260)
}

pub(super) fn skin() -> Result<[Vec<u8>; 3]> {
    let n = EDGE;
    let pairs = (0..n).flat_map(|y| (0..n).map(move |x| (x, y)));
    let at = |i: usize| (i as f64 + 0.5) / n as f64;
    let h: Vec<_> = pairs.clone().map(|(x, y)| height(at(x), at(y))).collect();
    let mut normal = Vec::with_capacity(n * n * 3);
    let mut albedo = Vec::with_capacity(n * n * 3);
    let mut roughness = Vec::with_capacity(n * n * 3);
    for (x, y) in pairs {
        let z = |a, b| h[a % n + (b % n) * n];
        let dx = z(x + 1, y) - z(x + n - 1, y);
        let dy = z(x, y + 1) - z(x, y + n - 1);
        let d = 2. * TILE_MM / n as f64;
        let normal_vec = unit([-dx, dy, d]);
        normal.extend(normal_vec.map(|t| byte(127.5 + 127.5 * t)));
        let mottling = |k| noise(k * at(x), k * at(y), k as i32);
        let tone = 1.4 * mottling(14.)
            + 2.7 * mottling(39.)
            + 4.1 * mottling(105.)
            + 5.4 * mottling(266.)
            + 740. * z(x, y);
        let r = 3.4 * mottling(29.) + 2.4 * mottling(8.);
        albedo.extend([
            byte(238. + tone),
            byte(238. + tone * 1.13 - r),
            byte(238. + tone * 1.13 - r),
        ]);
        roughness.extend([
            255,
            byte(135. + mottling(11.) * 11. + mottling(69.) * 16. - 440. * z(x, y)),
            0,
        ]);
    }
    Ok([
        encode(n, albedo)?,
        encode(n, normal)?,
        encode(n, roughness)?,
    ])
}

fn byte(x: f64) -> u8 {
    x.round().clamp(0., 255.) as u8
}

fn eye(x: f64, y: f64, pigment: f64) -> Point {
    let r = x.hypot(y);
    let a = y.atan2(x) / TAU + 0.5;
    // Warm scleral base with buried vessels and a soft grey limbus.
    let vessel = |freq: f64, radial: f64| {
        let t = a * freq + 0.42 * noise(a * freq, r * radial, freq as i32);
        bell(t.fract().abs(), 0.5, 0.036)
    };
    let vessels = (vessel(39., 0.39) + 0.56 * vessel(72., 0.86)) * smooth(r, 5.84, 13.);
    let blood = 24. * vessels;
    let rim = bell(r, 5.96, 0.65);
    let sclera = [
        216. - blood * 0.39 - rim * 46.,
        207. - blood - rim * 38.,
        199. - blood - rim * 26.,
    ];
    if r >= 6.06 {
        return sclera;
    }
    // Radial colour bands are perturbed independently at different depths.
    let theta = a + 0.0027 * noise(a * 51., r * 0.48, 51);
    let strand = |scale: f64, warp: f64| noise(theta * scale + warp * r, r * 0.64, scale as i32);
    let broad = strand(61., 0.12);
    let fine = strand(304., 0.33);
    let fibre = 0.36 * broad + 0.42 * strand(186., -0.13) + 0.46 * fine;
    let collarette = 3.41 + 0.31 * broad;
    let gold = bell(r, collarette, 0.27);
    let ring = bell(r, 4.98 + broad * 0.14, 0.081) * 0.21;
    let melanin = bell(r, 2.86 + 0.17 * broad, 0.91);
    let crypt = smooth(strand(84., -0.18), -0.39, -0.89) * bell(r, 3.69, 0.54);
    let light = (0.65 + 0.43 * fibre + 0.31 * gold - ring - 0.34 * crypt) * smooth(r, 5.89, 4.95);
    let iris = [
        31. + light * (58. + 33. * melanin),
        32. + light * (78. - 8. * melanin),
        30. + light * (82. - 29. * melanin),
    ];
    // Pigment turns grey-blue fibres brown. The fibres keep their relief.
    let brown = [
        24. + light * 76.,
        13. + light * (39. + 7. * gold),
        8. + light * 17.,
    ];
    let iris = crate::math::mix(iris, brown, pigment);
    let iris = crate::math::mix([9., 6., 5.], iris, smooth(r + 0.046 * fine, 2.03, 2.17));
    crate::math::mix(iris, sclera, smooth(r, 5.48, 6.06))
}

/// Pigment in the iris, from 0 for blue to 1 for dark brown. Darker skin nearly always comes with
/// brown eyes. Fair people differ, so each numbered face has eyes of its own.
fn eye_pigment(body: &crate::Body) -> f64 {
    let (least, most) = match body.appearance().tone {
        Tone::Light => (0., 0.6),
        Tone::Warm => (0.3, 1.),
        Tone::Brown => (0.86, 1.),
        Tone::Deep => (0.94, 1.),
    };
    mix(least, most, grain(body.person().request.face as i32, 4021))
}

pub(super) fn iris(body: &crate::Body) -> Result<Vec<u8>> {
    let pigment = eye_pigment(body);
    let n = EDGE;
    let mut data = Vec::with_capacity(n * n * 3);
    let coord = |i: usize| ((i as f64 + 0.5) / n as f64 - 0.5) * 32.;
    for y in 0..n {
        for x in 0..n {
            data.extend(eye(coord(x), coord(y), pigment).map(byte));
        }
    }
    encode(n, data)
}

fn encode(n: usize, data: Vec<u8>) -> Result<Vec<u8>> {
    let failed = |e: png::EncodingError| {
        Error::new("texture_encode", e.to_string(), "Choose a smaller study.")
    };
    let mut bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut bytes, n as u32, n as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut w = enc.write_header().map_err(failed)?;
        w.write_image_data(&data).map_err(failed)?;
        w.finish().map_err(failed)?;
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Appearance, Body, parse};

    #[test]
    fn patches_are_as_tall_and_deep_as_they_are_wide() {
        // Mean squared change over a tenth of a cell along each axis.
        let steps = [[0.1, 0., 0.], [0., 0.1, 0.], [0., 0., 0.1]];
        let change = steps.map(|step| {
            let mut sum = 0.;
            for i in 0..20_000 {
                let p = [0.37, 0.53, 0.71].map(|k| 400. * (k * f64::from(i)).fract() - 200.);
                let q: Point = std::array::from_fn(|n| p[n] + step[n]);
                sum += (patches(q, 1.) - patches(p, 1.)).powi(2);
            }
            sum
        });
        let most = change.iter().copied().fold(0., f64::max);
        assert!(change.iter().all(|c| *c > 0.9 * most), "{change:?}");
    }

    #[test]
    fn eyes_are_brown_in_dark_skin_and_differ_among_fair_people() {
        let pigment = |tone, face| {
            let who = format!("30y man 180cm 80kg face {face}");
            let body = Body::fit(&parse(&who).unwrap()).unwrap();
            eye_pigment(&body.with_appearance(Appearance {
                tone,
                ..Appearance::default()
            }))
        };
        let light: Vec<_> = (1..7).map(|face| pigment(Tone::Light, face)).collect();
        let spread =
            light.iter().copied().fold(0., f64::max) - light.iter().copied().fold(1., f64::min);
        assert!(spread > 0.2, "{light:?}");
        assert!(pigment(Tone::Deep, 1) > 0.9);
        // Red less blue over the outer half of the iris. Even a blue eye is warm near the pupil.
        let warmth = |pigment| {
            let across = (0..100).map(|i| eye(3.9 + 0.01 * f64::from(i), 0.4, pigment));
            across.fold(0., |sum, c| sum + c[0] - c[2])
        };
        assert!(warmth(0.) < 0. && warmth(1.) > 0.);
    }
}
