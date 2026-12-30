//! Original, periodic microrelief in millimetres and iris fibre coordinates.
//! No sampled images or external files. All colours written to PNG use sRGB.
use crate::{Error, Point, Result, Sex, Side, Tone, shape::smooth};
use std::f64::consts::{PI, TAU};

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

pub(crate) fn noise(x: f64, y: f64, period: i32) -> f64 {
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
    let cell = q.map(|x| x.floor() as i32);
    let t: Point = std::array::from_fn(|n| smooth(q[n] - q[n].floor(), 0., 1.));
    let line = |y: i32, z: i32| {
        // Each level is a field of its own.
        let level = cell[2] + z;
        let x = cell[0] + 57 * level;
        let y = cell[1] - 91 * level + y;
        let g = |x: i32| grain(x & 0xf_ffff, y & 0xf_ffff);
        mix(g(x), g(x + 1), t[0])
    };
    let sheet = |z| mix(line(0, z), line(1, z), t[1]);
    mix(sheet(0), sheet(1), t[2]) * 2. - 1.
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

/// Roughness, with oil in the pores.
pub(super) fn oil() -> Result<Vec<u8>> {
    let n = EDGE;
    let at = |i: usize| (i as f64 + 0.5) / n as f64;
    let mut data = Vec::with_capacity(n * n * 3);
    for y in 0..n {
        for x in 0..n {
            let field = |k| noise(k * at(x), k * at(y), k as i32);
            let rough = 135. + field(11.) * 11. + field(69.) * 16. - 440. * height(at(x), at(y));
            data.extend([255, byte(rough), 0]);
        }
    }
    encode(n, data)
}

pub(super) fn byte(x: f64) -> u8 {
    x.round().clamp(0., 255.) as u8
}

/// Texels along each side of the iris and sclera map. Its 32 mm hold 32 texels to the millimetre,
/// enough for the finest iris fibres.
const IRIS_EDGE: usize = 1024;
/// Radius of the iris root and of the pupil, in mm. The visible iris is 11.7 mm across on average
/// in adults (Rüfer, Schröder and Erb 2005, Cornea 24:259). A lit studio narrows the pupil to about
/// 4 mm.
const ROOT: f64 = 5.9;
const PUPIL: f64 = 2.05;

/// Smooth noise along one line, from -1 to 1. It repeats after `period`.
fn wave(x: f64, seed: i32, period: i32) -> f64 {
    let i = x.floor() as i32;
    let g = |k: i32| grain(k.rem_euclid(period), seed);
    mix(g(i), g(i + 1), smooth(x - x.floor(), 0., 1.)) * 2. - 1.
}

/// A dark hollow in the iris stroma (a crypt): its centre, its radial direction, its half length
/// along that direction and across it, and how deep it is.
struct Crypt {
    at: [f64; 2],
    way: [f64; 2],
    along: f64,
    across: f64,
    depth: f64,
}

/// The iris and sclera of one person, in millimetres on the front view of the globe, x to the
/// right and y down, with the corneal apex at the origin.
struct Eye {
    pigment: f64,
    seed: i32,
    crypts: Vec<Crypt>,
}

impl Eye {
    fn new(pigment: f64, seed: i32) -> Self {
        // Large crypts lie just outside the collarette, smaller ones inside it and near the root.
        let collarette = PUPIL + 0.33 * (ROOT - PUPIL);
        let groups = [
            (12, collarette + 0.2, collarette + 1., 0.11, 1.),
            (7, PUPIL + 0.4, collarette - 0.2, 0.07, 0.6),
            (18, ROOT - 0.9, ROOT - 0.3, 0.07, 0.45),
        ];
        let mut crypts = Vec::new();
        for (g, (count, inner, outer, size, depth)) in groups.into_iter().enumerate() {
            let s = seed + 40 + 10 * g as i32;
            for j in 0..count {
                let h = |k: i32| grain(j, s + k);
                let (sin, cos) = (TAU * h(0)).sin_cos();
                let r = mix(inner, outer, h(1));
                crypts.push(Crypt {
                    at: [r * cos, r * sin],
                    way: [cos, sin],
                    along: size * (1.6 + 1.6 * h(2)),
                    across: size * (0.8 + 0.9 * h(3)),
                    depth,
                });
            }
        }
        Self {
            pigment,
            seed,
            crypts,
        }
    }

    /// Radial fibres. `u` counts them round the eye, and each one breaks and rejoins along its length.
    fn fibres(&self, u: f64, r: f64, rho: f64, count: i32, width: f64, seed: i32) -> f64 {
        let u = u * f64::from(count);
        let pitch = TAU * r.max(0.5) / f64::from(count);
        let here = u.floor() as i32;
        let mut light = 0.;
        // A bundle can split across the edge of a sector. Follow the
        // neighbouring strands too, including across the angular seam.
        for i in here - 1..=here + 1 {
            let k = i.rem_euclid(count);
            let h = |s: i32| grain(k, seed + s);
            let start = h(1);
            let drift = 0.26 * (h(4) - 0.5) + 0.15 * (rho * (8. + 12. * h(6)) + TAU * h(5)).sin();
            let across = (u - f64::from(i) - 0.5 - drift) * pitch;
            let wide = (width * (0.5 + 0.83 * h(0))).min(0.56 * pitch);
            if across.abs() >= 2. * wide {
                continue;
            }
            let gate = smooth(
                wave(rho * (3. + 4. * start) + 13. * start, seed + 2, 1 << 20),
                -0.42,
                0.32,
            );
            light += bell(across, 0., wide)
                * smooth(across.abs() / wide, 2., 1.45)
                * gate
                * (0.42 + 0.58 * h(3));
        }
        light
    }

    /// Linear colour of the iris. Light fibres lie over a dark back that shows through the gaps.
    fn iris(&self, x: f64, y: f64) -> Point {
        let s = self.seed;
        let r = x.hypot(y);
        let turn = (y.atan2(x) / TAU).rem_euclid(1.);
        let rho = ((r - PUPIL) / (ROOT - PUPIL)).clamp(0., 1.);
        // The collarette lies about a third of the way out and zigzags.
        let collarette =
            0.3 + 0.07 * wave(turn * 11., s + 1, 11) + 0.025 * wave(turn * 46., s + 2, 46);
        let out = smooth(rho - collarette, -0.04, 0.04);
        // Fibres beyond the collarette wander more than those inside it.
        let wander = 0.01 * wave(turn * 9. + 0.35 * r, s + 3, 9)
            + 0.004 * wave(turn * 37. - 1.4 * r, s + 4, 37);
        let u = turn + (0.35 + 0.65 * out) * wander + 0.004 * (TAU * turn * 3. + 1.3).sin() * rho;
        let braids = turn + 0.61 * wander + 0.0021 * wave(turn * 29. + 0.42 * r, s + 125, 29);
        let radial = 0.59 * self.fibres(u, r, rho, 146, 0.056, s + 10)
            + 0.51 * self.fibres(braids, r, rho, 278, 0.028, s + 20);
        let fine = self.fibres(turn + 0.27 * wander, r, rho, 387, 0.021, s + 30);
        let fibre = mix(0.58 * fine + 0.44 * radial, radial + 0.19 * fine, out);
        let crypt = self.crypts.iter().fold(0., |most: f64, c| {
            let d = [x - c.at[0], y - c.at[1]];
            let along = (d[0] * c.way[0] + d[1] * c.way[1]) / c.along;
            let across = (d[1] * c.way[0] - d[0] * c.way[1]) / c.across;
            most.max(c.depth * smooth(1. - along * along - across * across, 0., 0.5))
        });
        // Contraction furrows: broken rings in the outer third.
        let furrow: f64 = [(0.63, 0.02), (0.75, 0.022), (0.86, 0.024)]
            .iter()
            .zip(0..)
            .map(|(&(at, width), j)| {
                let arc = smooth(
                    wave(turn * 7. + 3.1 * f64::from(j), s + 70 + j, 7),
                    -0.1,
                    0.5,
                );
                arc * bell(
                    rho + 0.013 * wave(turn * 21., s + 80 + j, 21)
                        + 0.046 * wave(turn * 8., s + 84 + j, 8),
                    at,
                    width,
                )
            })
            .sum();
        // The dark pigment of the back turns over the pupil margin as a ruff.
        let ruff = bell(r - PUPIL - 0.02 * wave(turn * 90., s + 90, 90), 0.08, 0.07);
        let wreath = bell(rho, collarette, 0.035) * (0.6 + 0.4 * wave(turn * 140., s + 91, 140));
        let tone = 0.85
            + 0.15 * wave(turn * 13. + 0.5 * r, s + 96, 13)
            + 0.08 * wave(turn * 5. - 0.3 * r, s + 97, 5);
        // Coarser bundles span the valleys between fine fibres. A few
        // are missing beyond a crypt. Vary their length independently
        // of the pigment near the pupil.
        let bundle = self.fibres(turn + 0.69 * wander, r, rho, 59, 0.137, s + 110);
        let open_work = (0.73 + 0.27 * wave(turn * 49. + r * 0.28, s + 118, 49)) * bundle;
        let stroma = (0.174 + 1.24 * fibre + 0.25 * wreath + 0.46 * open_work - 0.149 * furrow)
            * tone
            * (1. - 0.6 * crypt)
            // The iris darkens towards its root, the limbal ring.
            * (1. - 0.55 * smooth(r, ROOT - 1.29, ROOT - 0.08))
            * (1. - 0.5 * ruff);
        let st = (2.4 * stroma).clamp(0., 2.2);
        // A blue iris has little melanin and scatters. Melanin browns it, most of all near the
        // pupil, so even a blue eye can be amber there.
        let near = smooth(rho, collarette + 0.12, collarette - 0.08);
        let p = self.pigment;
        let sector = wave(turn * 12. + 0.12 * r, s + 119, 12);
        let m = (p
            + 0.57 * sector * (1. - p) * p
            + 0.88 * near * (1. - p) * (0.54 + 0.46 * wave(turn * 17., s + 92, 17)))
        .clamp(0., 1.);
        let blue = [0.016 + 0.068 * st, 0.022 + 0.088 * st, 0.03 + 0.104 * st];
        let amber = [0.031 + 0.134 * st, 0.02 + 0.086 * st, 0.008 + 0.021 * st];
        // Dense pigment absorbs light scattered back by the fibres.
        // Attenuate their brown component in linear light, before the
        // pupil, the white and the separate corneal reflection.
        let brown = [0.018 + 0.075 * st, 0.011 + 0.037 * st, 0.006 + 0.015 * st];
        let transmission = 1. - 0.68 * smooth(p, 0.6, 1.);
        let brown = brown.map(|value| value * transmission);
        let iris: Point = std::array::from_fn(|c| {
            blue[c] * (1. - m) + amber[c] * m * (1. - p) + brown[c] * m * p
        });
        let open = smooth(
            r + 0.038 * wave(turn * 8., s + 120, 8) + 0.021 * wave(turn * 60., s + 93, 60),
            PUPIL - 0.03,
            PUPIL + 0.05,
        );
        crate::math::mix([0.004, 0.0035, 0.0033], iris, open)
    }

    /// Colour in sRGB, with `sigma` the absorption of the vessels over this texel.
    fn at(&self, x: f64, y: f64, sigma: Point) -> Point {
        let s = self.seed;
        let r = x.hypot(y);
        let turn = (y.atan2(x) / TAU).rem_euclid(1.);
        // Warm off-white, grey where it thins at the limbus, pinker towards the corners that the
        // lids leave open.
        let side = (TAU * turn).cos().abs();
        let grey =
            1. - (0.42 + 0.05 * wave(turn * 23., s + 121, 23)) * (-(r - ROOT).max(0.) / 1.36).exp();
        // Faint radial variation in the white. Both the pigment and the
        // branching vessels remain attached to the moving globe. Leave
        // the shadow of the eyelid and glints to the actual light.
        let cloud = wave(turn * 57. + r * 0.31, s + 122, 57);
        let blush = wave(turn * 14. + r * 0.26, s + 123, 14);
        let pink = smooth(r, 6.4, 13.2) * (0.4 + 0.6 * side) * (1. + 0.23 * blush);
        let sclera: Point = std::array::from_fn(|c| {
            [0.46, 0.414, 0.38][c]
                * grey
                * (1. + 0.028 * cloud)
                * (1. - pink * [0.038, 0.24, 0.27][c])
                * (-sigma[c]).exp()
        });
        let wide = (TAU * turn).sin().abs();
        let limbus = ROOT + 0.06 * wave(turn * 6., s + 94, 6) + 0.05 * wave(turn * 17., s + 95, 17)
            - 0.1 * wide;
        let blend = smooth(r, limbus - 0.25, limbus + 0.36 + 0.16 * wide);
        let colour = if blend < 1. {
            crate::math::mix(self.iris(x, y), sclera, blend)
        } else {
            sclera
        };
        colour.map(super::atlas::srgb)
    }
}

/// Absorption of the conjunctival vessels on the map. They grow from the corners of the eye
/// towards the limbus. A branch splits its parent's calibre by Murray's law: the cubes of the
/// two add up to the cube of the parent (Murray 1926, PNAS 12:207).
fn vessels(n: usize, seed: i32) -> Vec<Point> {
    struct Draw(i32, i32);
    impl Draw {
        fn uniform(&mut self) -> f64 {
            self.0 += 1;
            grain(self.0, self.1)
        }
        fn normal(&mut self, sd: f64) -> f64 {
            let a = self.uniform().max(1e-12);
            sd * (-2. * a.ln()).sqrt() * (TAU * self.uniform()).cos()
        }
    }
    // Start, end, calibre and weight in mm. Deep vessels show fainter through the conjunctiva.
    type Segment = ([f64; 2], [f64; 2], f64, f64);
    fn grow(
        draw: &mut Draw,
        out: &mut Vec<Segment>,
        mut at: [f64; 2],
        mut heading: f64,
        mut calibre: f64,
        weight: f64,
        steps: usize,
    ) {
        // Grow by arc length. The same length along the globe covers fewer
        // texels near a canthus than it does near the iris. A bend persists
        // for several steps, with smaller excursions along it.
        let mut bend = 0.;
        for _ in 0..steps {
            let r = at[0].hypot(at[1]);
            let toward = (-at[1]).atan2(-at[0]);
            let turn = (toward - heading + PI).rem_euclid(TAU) - PI;
            bend = 0.56 * bend + draw.normal(0.151);
            heading += 0.12 * turn + bend;
            let slip = heading - toward;
            let radial = (1. - (r / 12.1).powi(2)).max(0.).sqrt() * slip.cos();
            let across = slip.sin();
            let next = [
                at[0] + 0.095 * (at[1] * across - at[0] * radial) / r,
                at[1] - 0.095 * (at[0] * across + at[1] * radial) / r,
            ];
            if next[0].hypot(next[1]) < 6.4 || calibre < 0.012 {
                break;
            }
            out.push((at, next, calibre, weight));
            at = next;
            calibre *= 0.997;
            if draw.uniform() < 0.039 {
                let share = mix(0.53, 0.83, draw.uniform());
                let side = if draw.uniform() < 0.5 { -1. } else { 1. };
                let fork = side * mix(0.4, 0.92, draw.uniform());
                let branch = calibre * (1. - share).cbrt();
                grow(draw, out, at, heading + fork, branch, weight, steps * 2 / 5);
                heading -= (1. - share) * fork;
                calibre *= share.cbrt();
            }
        }
    }
    let mut draw = Draw(0, seed);
    let mut segments = Vec::new();
    // Start inside the projected silhouette of the 24.2 mm globe. Seed
    // both corners separately. One feeder follows the open strip of
    // conjunctiva, the others spread above and below it under the lids.
    for side in [0., PI] {
        for i in 0..9 {
            let offset = if i == 0 {
                draw.normal(0.065)
            } else {
                0.15 * (i as f64 - 4.5) + draw.normal(0.064)
            };
            let angle = side + offset;
            let r = mix(11.35, 11.9, draw.uniform());
            let (lo, hi, weight) = match i {
                0 => (0.073, 0.104, 1.),
                2 | 5 | 8 => (0.12, 0.2, 0.32),
                _ => (0.048, 0.095, 0.86),
            };
            let calibre = mix(lo, hi, draw.uniform());
            let start = [r * angle.cos(), r * angle.sin()];
            let heading = angle + PI + draw.normal(0.23);
            grow(
                &mut draw,
                &mut segments,
                start,
                heading,
                calibre,
                weight,
                106,
            );
        }
    }
    // Blood absorbs green and blue most.
    let absorb = [0.14, 0.74, 0.69];
    let texel = 32. / n as f64;
    let index = |x: f64| ((x / 32. + 0.5) * n as f64 - 0.5).clamp(0., (n - 1) as f64);
    let mut sigma = vec![[0.; 3]; n * n];
    for (a, b, calibre, weight) in segments {
        let reach = 3. * calibre + 0.1;
        // Integrate fine branches over a texel, preserving optical depth.
        let radius = 0.46 * calibre;
        let width = radius.hypot(0.5 * texel);
        let strength = weight * radius / width;
        let v = [b[0] - a[0], b[1] - a[1]];
        let length = v[0] * v[0] + v[1] * v[1];
        let (x0, x1) = (
            index(a[0].min(b[0]) - reach) as usize,
            index(a[0].max(b[0]) + reach) as usize,
        );
        let (y0, y1) = (
            index(a[1].min(b[1]) - reach) as usize,
            index(a[1].max(b[1]) + reach) as usize,
        );
        for j in y0..=y1 {
            for i in x0..=x1 {
                let p = [
                    ((i as f64 + 0.5) / n as f64 - 0.5) * 32.,
                    ((j as f64 + 0.5) / n as f64 - 0.5) * 32.,
                ];
                let t = (((p[0] - a[0]) * v[0] + (p[1] - a[1]) * v[1]) / length).clamp(0., 1.);
                let d = (p[0] - a[0] - t * v[0]).hypot(p[1] - a[1] - t * v[1]) / width;
                let value = strength * (-d * d).exp() * smooth(p[0].hypot(p[1]), 6.4, 7.45);
                for (cell, k) in sigma[j * n + i].iter_mut().zip(absorb) {
                    *cell = f64::max(*cell, value * k);
                }
            }
        }
    }
    sigma
}

/// Pigment in the iris, from 0 for blue to 1 for dark brown. Darker skin nearly always comes with
/// brown eyes. Fair people differ, so each numbered face has eyes of its own.
fn eye_pigment(body: &crate::Body) -> f64 {
    let (least, most) = match body.appearance().tone {
        Tone::Light => (0., 0.6),
        Tone::Warm => (0.68, 1.),
        Tone::Brown => (0.86, 1.),
        Tone::Deep => (0.94, 1.),
    };
    mix(least, most, grain(body.person().request.face as i32, 4021))
}

/// Both eyes share the person's pigment. Each has its own fibres,
/// crypts and conjunctival vessels, unchanged by pose or lighting.
/// Reserve room for the separate noise fields within signed indices.
fn eye_seed(face: u32, family: Sex, side: Side) -> i32 {
    // Each chart consumes a range of offsets for separate noise
    // fields. Two consecutive seeds would reuse many of those fields
    // on opposite sides, e.g. a valley in one eye as a fibre in the other.
    // Face numbers are local to a surface family. Keep the same
    // iris through growth, a change of build or a change of pigment.
    let field = match family {
        Sex::Male => 5009,
        Sex::Female => 5011,
    };
    let seed = ((hash(face as i32, field) >> 3) * 2) as i32;
    if side == Side::Left {
        seed
    } else {
        seed ^ (1 << 29)
    }
}

pub(super) fn iris(body: &crate::Body, side: Side) -> Result<Vec<u8>> {
    let request = &body.person().request;
    let seed = eye_seed(request.face, request.sex, side);
    let eye = Eye::new(eye_pigment(body), seed);
    let n = IRIS_EDGE;
    let sigma = vessels(n, seed + 100);
    let coord = |i: usize| ((i as f64 + 0.5) / n as f64 - 0.5) * 32.;
    let mut data = Vec::with_capacity(n * n * 3);
    for y in 0..n {
        for x in 0..n {
            data.extend(eye.at(coord(x), coord(y), sigma[y * n + x]).map(byte));
        }
    }
    encode(n, data)
}

/// A square PNG of `n` texels a side, with three channels or, where `data` holds four for each texel,
/// with an alpha as well.
pub(super) fn encode(n: usize, data: Vec<u8>) -> Result<Vec<u8>> {
    let failed = |e: png::EncodingError| {
        Error::new("texture_encode", e.to_string(), "Choose a smaller study.")
    };
    let mut bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut bytes, n as u32, n as u32);
        enc.set_color(if data.len() == 4 * n * n {
            png::ColorType::Rgba
        } else {
            png::ColorType::Rgb
        });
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
    fn patches_pass_through_levels_of_plain_noise() {
        for i in 0..2000 {
            let p = [0.37, 0.53, 0.71].map(|k| 900. * (k * f64::from(i)).fract() - 450.);
            let z = (0.7 * p[2]).floor();
            let level = |z: f64| noise(0.7 * p[0] + 57. * z, 0.7 * p[1] - 91. * z, 1 << 20);
            let expected = mix(level(z), level(z + 1.), smooth(0.7 * p[2] - z, 0., 1.));
            assert!((patches(p, 0.7) - expected).abs() < 1e-9, "{p:?}");
        }
    }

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

    /// Luminance of linear sRGB.
    fn luma(c: Point) -> f64 {
        0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
    }

    #[test]
    fn iris_fibres_run_out_from_the_pupil_and_not_round_it() {
        // Step 0.01 mm round a circle and out along a radius. Radial fibres change from step to
        // step round the eye and hardly at all along their length. A lattice of rings and spokes,
        // as the value noise in polar coordinates drew before, changes as much both ways.
        let eye = Eye::new(0.2, 5);
        let mut round = 0.;
        let mut out = 0.;
        for k in 0..40 {
            let angle = TAU * f64::from(k) / 40.;
            let at = |r: f64, t: f64| luma(eye.iris(r * (angle + t).cos(), r * (angle + t).sin()));
            for i in 0..20 {
                let r = 4.2 + 0.01 * f64::from(i);
                out += (at(r + 0.01, 0.) - at(r, 0.)).abs();
                let t = 0.01 * f64::from(i) / 4.2;
                round += (at(4.2, t + 0.01 / 4.2) - at(4.2, t)).abs();
            }
        }
        assert!(round > 3. * out, "round {round} out {out}");
    }

    #[test]
    fn dense_pigment_darkens_the_iris_without_hiding_the_fibres() {
        for seed in [0, 3, 9] {
            let amber = Eye::new(0.6, seed);
            let pupil = luma(amber.iris(0., 0.));
            let ring = |eye: &Eye| {
                (0..360)
                    .map(|k| {
                        let (s, c) = (TAU * f64::from(k) / 360.).sin_cos();
                        luma(eye.iris(4.2 * c, 4.2 * s))
                    })
                    .collect::<Vec<_>>()
            };
            let mean = |sample: &[f64]| sample.iter().sum::<f64>() / sample.len() as f64;
            let light = mean(&ring(&amber));
            for pigment in [0.94, 1.] {
                let eye = Eye::new(pigment, seed);
                let fibres = ring(&eye);
                let dark = mean(&fibres);
                // Appearance targets in linear light for this material.
                assert!(
                    dark < 0.5 * light && dark > 2. * pupil,
                    "{seed} {dark} {light}"
                );
                let spread =
                    fibres.iter().map(|v| (v - dark).abs()).sum::<f64>() / fibres.len() as f64;
                assert!(spread > 0.1 * dark, "{seed} {dark} {spread}");
                for x in [0., -10.5, 10.5] {
                    assert_eq!(eye.at(x, 0., [0.; 3]), amber.at(x, 0., [0.; 3]));
                }
            }
        }
    }

    #[test]
    fn the_pupil_is_dark_and_the_iris_darkens_towards_its_root() {
        let eye = Eye::new(0.3, 9);
        let ring = |r: f64| {
            (0..720)
                .map(|k| {
                    let (s, c) = (TAU * f64::from(k) / 720.).sin_cos();
                    luma(eye.iris(r * c, r * s))
                })
                .sum::<f64>()
                / 720.
        };
        assert!(ring(1.) < 0.005, "{}", ring(1.));
        // Measured irides reflect a few to some fifteen percent of visible light.
        let middle = ring(4.2);
        assert!((0.04..0.16).contains(&middle), "{middle}");
        assert!(
            ring(ROOT - 0.15) < 0.8 * middle,
            "{} {middle}",
            ring(ROOT - 0.15)
        );
    }

    #[test]
    fn vessels_run_in_from_the_corners_and_stop_short_of_the_iris() {
        let n = 256;
        let sigma = vessels(n, 17);
        let (mut sides, mut poles) = (0., 0.);
        for y in 0..n {
            for x in 0..n {
                let p = [x, y].map(|i| ((i as f64 + 0.5) / n as f64 - 0.5) * 32.);
                let s = sigma[y * n + x][1];
                if p[0].hypot(p[1]) < 6.3 {
                    assert_eq!(s, 0., "{p:?}");
                }
                if p[0].abs() > p[1].abs() {
                    sides += s
                } else {
                    poles += s
                }
            }
        }
        assert!(sides > 3. * poles && sides > 0., "{sides} {poles}");
    }

    #[test]
    fn surface_vessels_reach_the_visible_white_on_both_sides() {
        let n = 512;
        for seed in [0, 17, 93] {
            let sigma = vessels(n, seed);
            for sign in [-1., 1.] {
                let mut area = 0.;
                for y in n / 2 - 32..n / 2 + 32 {
                    for x in n / 2 + 112..n / 2 + 176 {
                        let i = if sign < 0. { n - 1 - x } else { x };
                        let [r, g, b] = sigma[y * n + i];
                        assert!(r.is_finite() && g >= b && b >= r && r >= 0.);
                        area += 1. - (-g).exp();
                    }
                }
                assert!(
                    area > 1.,
                    "seed {seed} side {sign} integrated absorption {area}"
                );
            }
        }
    }

    #[test]
    fn two_irises_keep_their_own_fibres_and_vessels() {
        for face in [0, 7, 14, u32::MAX] {
            let pair = |family| [Side::Left, Side::Right].map(|s| eye_seed(face, family, s));
            let [left, right] = pair(Sex::Male);
            let [other, mate] = pair(Sex::Female);
            for (a, b) in [(left, right), (other, mate), (left, other), (right, mate)] {
                assert!(a.abs_diff(b) > 256);
            }
            assert_eq!([left, right], pair(Sex::Male));
            assert_eq!([other, mate], pair(Sex::Female));
            let sample = |s| {
                let eye = Eye::new(0.45, s);
                (0..256)
                    .map(|i| {
                        let (y, x) = (TAU * f64::from(i) / 256.).sin_cos();
                        eye.at(4.15 * x, 4.15 * y, [0.; 3])
                    })
                    .collect::<Vec<_>>()
            };
            let a = sample(left);
            assert_eq!(a, sample(left));
            assert!(a != sample(other));
            let changed = a
                .iter()
                .zip(sample(right))
                .filter(|(x, y)| **x != *y)
                .count();
            assert!(changed > 220, "face {face}, {changed} samples differ");
            let vessels_at = |s| vessels(128, s + 100);
            let a = vessels_at(left);
            assert_eq!(a, vessels_at(left));
            assert!(a != vessels_at(right));
            assert!(a != vessels_at(other));
        }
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
            let eye = Eye::new(pigment, 3);
            let across = (0..100).map(|i| eye.at(3.9 + 0.01 * f64::from(i), 0.4, [0.; 3]));
            across.fold(0., |sum, c| sum + c[0] - c[2])
        };
        assert!(warmth(0.) < 0. && warmth(1.) > 0.);
        assert!(warmth(pigment(Tone::Warm, 1)) > 0.);
    }
}
