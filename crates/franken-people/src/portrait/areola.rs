//! The nipple and the areola around it, on the chest of an adult. Both are placed on the person's own
//! surface and drawn to its measure in millimetres, then painted into the sheet of the body: their
//! pigment, the raised glands of the areola, its fine wrinkles, and the relief of the nipple. The sheet
//! only bends the light. The surface itself stays smooth, so the nipple shows no outline from the side.
//! Bodies under 18 have none.
use super::{
    detail::{Ground, furrows},
    micro::{grain, patches},
};
use crate::{
    Body, Point, Sex,
    basis::Region,
    math::{add, cross, dot, length, mix, mul, sub, unit},
    shape::smooth,
};

/// Half the width and half the height of the areola, the radius of the nipple and how far it stands
/// out, in millimetres.
#[derive(Clone, Copy, Debug)]
struct Size {
    areola: [f64; 2],
    nipple: f64,
    height: f64,
}

/// In 600 breasts of 300 adult women the areola measured 40 mm across, and the nipple 13 mm across and
/// 9 mm high (Sanuki 2009).
const WOMAN: Size = Size {
    areola: [20., 20.],
    nipple: 6.5,
    height: 9.,
};
/// 91 of 100 men had an oval areola, 27 mm wide and 20 mm high (Beer 2001). The nipple is 6.9 mm
/// across (Yue 2018). No measure of how far it stands out was found, and 2 mm is a guess kept low.
const MAN: Size = Size {
    areola: [13.5, 10.],
    nipple: 3.45,
    height: 2.,
};

/// The most raised glands counted on one areola, among 399 breasts (Kandi 2023).
const MOST_GLANDS: usize = 25;

/// Share of stature at which the notch of the breastbone lies, the mean of the men of ANSUR II.
const NOTCH_MAN: f64 = 0.8191;
/// In 158 men a tape on the skin from the notch to the nipple measured 204.2 mm (Yue 2018). Scale it
/// with stature from the mean of the men of ANSUR II, 1756.2 mm.
const NOTCH_TO_NIPPLE: f64 = 204.2 / 1756.2;

/// One side of the chest.
#[derive(Clone, Debug)]
struct Side {
    centre: Point,
    out: Point,
    across: Point,
    up: Point,
    size: Size,
    /// Place on the areola in millimetres, and radius, of each raised gland.
    glands: Vec<[f64; 3]>,
    /// How much darker than the skin around it.
    dark: f64,
    shift: Point,
}

/// Both nipples and areolae of one person, or none.
#[derive(Clone, Debug, Default)]
pub(super) struct Chest {
    sides: Vec<Side>,
    field: i32,
}

/// A level section of the trunk, as segments in the plane at one height.
struct Section(Vec<[[f64; 2]; 2]>);

impl Section {
    fn new(band: &[[Point; 3]], z: f64) -> Self {
        let mut out = Vec::new();
        for p in band {
            let mut ends = Vec::with_capacity(2);
            for k in 0..3 {
                let (a, b) = (p[k], p[(k + 1) % 3]);
                if (a[2] - z) * (b[2] - z) < 0. {
                    let t = (z - a[2]) / (b[2] - a[2]);
                    ends.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
                }
            }
            if let [a, b] = ends[..] {
                out.push([a, b]);
            }
        }
        Self(out)
    }

    /// The front of the section where it crosses `x`.
    fn front(&self, x: f64) -> Option<f64> {
        self.0
            .iter()
            .filter(|[a, b]| (a[0] - x) * (b[0] - x) <= 0. && a[0] != b[0])
            .map(|[a, b]| a[1] + (x - a[0]) / (b[0] - a[0]) * (b[1] - a[1]))
            .min_by(f64::total_cmp)
    }

    /// Length of a tape drawn taut around the section.
    fn girth(&self) -> f64 {
        let mut p: Vec<[f64; 2]> = self.0.iter().flatten().copied().collect();
        p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        let turn = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
            (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
        };
        let mut hull: Vec<[f64; 2]> = Vec::new();
        for pass in [p.clone(), p.into_iter().rev().collect()] {
            let start = hull.len();
            for q in pass {
                while hull.len() >= start + 2
                    && turn(hull[hull.len() - 2], hull[hull.len() - 1], q) <= 0.
                {
                    hull.pop();
                }
                hull.push(q);
            }
            hull.pop();
        }
        (0..hull.len())
            .map(|k| {
                let (a, b) = (hull[k], hull[(k + 1) % hull.len()]);
                (b[0] - a[0]).hypot(b[1] - a[1])
            })
            .sum()
    }

    /// Where a tape laid across the front from the middle line reaches `along` millimetres, on the side
    /// whose sign `side` gives.
    fn reach(&self, side: f64, along: f64) -> Option<[f64; 2]> {
        let mut last = [0., self.front(0.)?];
        let mut gone = 0.;
        for k in 1..400 {
            let x = side * 0.5 * f64::from(k);
            let here = [x, self.front(x)?];
            gone += (here[0] - last[0]).hypot(here[1] - last[1]);
            if gone >= along {
                return Some(here);
            }
            last = here;
        }
        None
    }
}

impl Chest {
    pub(super) fn new(body: &Body, field: i32) -> Self {
        let request = &body.person().request;
        if request.age_years < 18. {
            return Self::default();
        }
        let own: Vec<Point> = body.vertices.iter().map(|&p| mul(p, 1000.)).collect();
        let rest = &body.basis.points;
        let trunk: Vec<bool> = body
            .basis
            .regions
            .iter()
            .map(|r| *r == Region::Body)
            .collect();
        let faces = body.triangles();
        let (low, high) = own
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[2]), b.max(p[2])));
        let stature = high - low;
        // The trunk between the hips and the neck.
        let chest = low + 0.55 * stature..low + 0.86 * stature;
        let band: Vec<[Point; 3]> = faces
            .iter()
            .filter(|f| f.iter().all(|&i| trunk[i as usize]))
            .map(|f| f.map(|i| own[i as usize]))
            .filter(|p| p.iter().any(|q| chest.contains(&q[2])))
            .collect();
        let male = request.sex == Sex::Male;
        let own_random = |k: i32| grain(field, 7300 + k);
        let mut sides = Vec::new();
        for side in [1., -1.] {
            let centre = if male {
                // A tape from the middle line to the nipple measures 2.4 cm and 0.09 of the girth of the
                // chest at that height (Beer 2001). Lower the height until a tape laid on the skin from
                // the notch to the nipple is as long as in Yue 2018.
                let notch_z = low + NOTCH_MAN * stature;
                let Some(notch_y) = Section::new(&band, notch_z).front(0.) else {
                    return Self::default();
                };
                let notch = [0., notch_y, notch_z];
                let far = NOTCH_TO_NIPPLE * stature;
                let at = |z: f64| {
                    let s = Section::new(&band, z);
                    let [x, y] = s.reach(side, 24. + 0.09 * s.girth())?;
                    Some([x, y, z])
                };
                let tape = |p: Point| {
                    let (mut last, mut gone) = (notch, 0.);
                    for k in 1..=40 {
                        let c = mix(notch, p, f64::from(k) / 40.);
                        let on = [
                            c[0],
                            Section::new(&band, c[2]).front(c[0]).unwrap_or(c[1]),
                            c[2],
                        ];
                        gone += length(sub(on, last));
                        last = on;
                    }
                    gone
                };
                let (mut top, mut bottom) = (notch_z - 60., notch_z - 1.6 * far);
                for _ in 0..16 {
                    let z = 0.5 * (top + bottom);
                    match at(z) {
                        Some(p) if tape(p) < far => top = z,
                        _ => bottom = z,
                    }
                }
                let Some(p) = at(0.5 * (top + bottom)) else {
                    return Self::default();
                };
                p
            } else {
                // The nipple marks the point of the breast.
                let Some(i) = (0..own.len())
                    .filter(|&i| {
                        let [x, _, z] = mul(rest[i], 1000.);
                        trunk[i]
                            && (40.0..150.).contains(&(side * x))
                            && (1240.0..1400.).contains(&z)
                    })
                    .min_by(|&a, &b| own[a][1].total_cmp(&own[b][1]))
                else {
                    return Self::default();
                };
                own[i]
            };
            // The surface faces this way around the centre.
            let mut out = [0.; 3];
            for f in faces {
                let p = f.map(|i| own[i as usize]);
                if p.iter().all(|&q| length(sub(q, centre)) < 14.) {
                    out = add(out, cross(sub(p[1], p[0]), sub(p[2], p[0])));
                }
            }
            if out[1] > 0. {
                out = mul(out, -1.);
            }
            let out = if length(out) > 0. {
                unit(out)
            } else {
                [0., -1., 0.]
            };
            let lateral = [side, 0., 0.];
            let across = unit(sub(lateral, mul(out, dot(lateral, out))));
            let mut up = unit(cross(across, out));
            if up[2] < 0. {
                up = mul(up, -1.);
            }
            // Each person's areolae differ in size and shade, and the two sides a little from each other.
            let k = if side > 0. { 0 } else { 40 };
            let base = if male { MAN } else { WOMAN };
            let scale = (0.8 + 0.45 * own_random(1)) * (0.96 + 0.08 * own_random(2 + k));
            let size = Size {
                areola: base.areola.map(|r| r * scale),
                nipple: base.nipple * (0.85 + 0.3 * own_random(3)),
                height: base.height * (0.7 + 0.5 * own_random(4)),
            };
            // On average 5.0 glands stand out on one areola, spread as widely, 0 to 25 (Kandi 2023):
            // a count drawn with that mean from an exponential law. They are counted on women. Fewer
            // are drawn for men, and how many fewer is a guess.
            let mean = if male { 2.5 } else { 5. };
            let count = (-mean * (1. - 0.999 * own_random(5 + k)).ln()).floor() as usize;
            let glands = (0..count.min(MOST_GLANDS))
                .map(|g| {
                    let g = g as i32 + 100 * k;
                    let turn = std::f64::consts::TAU * own_random(10 + 3 * g);
                    let from = 0.5 + 0.42 * own_random(11 + 3 * g);
                    let [rx, ry] = size.areola;
                    [
                        from * rx * turn.cos(),
                        from * ry * turn.sin(),
                        0.55 + 0.6 * own_random(12 + 3 * g),
                    ]
                })
                .collect();
            sides.push(Side {
                centre,
                out,
                across,
                up,
                size,
                glands,
                dark: 0.75 + 0.5 * own_random(6),
                shift: std::array::from_fn(|n| 300. * own_random(20 + n as i32 + k)),
            });
        }
        Self { sides, field }
    }

    /// How many nipples it paints.
    #[cfg(test)]
    pub(super) fn count(&self) -> usize {
        self.sides.len()
    }

    /// What the nipple and the areola add to the skin at a point of the person's own surface, and how
    /// much of it the nipple covers, where no hair grows.
    pub(super) fn at(&self, own: Point, texel: f64) -> (Ground, f64) {
        let mut g = Ground::default();
        let mut bare = 0.;
        for s in &self.sides {
            let v = sub(own, s.centre);
            let [rx, ry] = s.size.areola;
            let (u, w) = (dot(v, s.across), dot(v, s.up));
            if dot(v, s.out).abs() > 15. || u.abs() > 1.4 * rx || w.abs() > 1.4 * ry {
                continue;
            }
            let seed = add(own, s.shift);
            // An uneven border that fades over several millimetres.
            let wobble = 1.
                + 0.1 * patches(seed, 0.09)
                + 0.06 * patches(seed, 0.3)
                + 0.025 * patches(seed, 0.9);
            let r = (u / rx).hypot(w / ry) / wobble;
            let areola = smooth(r, 1.22, 0.78);
            // No nipple is quite round.
            let d = u.hypot(w) / (1. + 0.07 * patches(seed, 0.35));
            let n = s.size.nipple;
            let nipple = smooth(d, 1.1 * n, 0.85 * n);
            // Its colour runs out into the areola. Ending where its side is steepest, it outlined a bead.
            let tint = smooth(d, 1.45 * n, 0.55 * n);
            // A column that widens to its base, with a rounded top, on a low mound. Its sides slope gently,
            // because steep ones drawn only in the light look like a bead stuck on the skin.
            let column = smooth(d, 1.6 * n, 0.3 * n) * (0.9 + 0.1 * smooth(d, 0.8 * n, 0.));
            let mound = 0.08 * s.size.height * smooth(r, 1.05, 0.25);
            let mut height = s.size.height * column + mound;
            // Fine wrinkles cover the areola, and the nipple is creased and rough.
            height -= 0.6
                * areola
                * (1. - nipple)
                * furrows(seed, s.out, 1.1, texel, self.field.wrapping_add(61));
            // Deep creases wander over the nipple between soft lumps.
            let crease = (1. - patches(seed, 0.9).abs()).powi(5);
            height += nipple
                * (0.35 * patches(seed, 0.5) + 0.12 * patches(seed, 1.8)
                    - 0.8 * crease
                    - 0.5 * furrows(seed, s.out, 0.7, texel, self.field.wrapping_add(62)));
            let mut blood = 0.1 * areola + 0.16 * tint;
            for &[gu, gw, radius] in &s.glands {
                let k = (u - gu).hypot(w - gw) / radius;
                let raised = smooth(k, 1.25, 0.15);
                height += 0.28 * raised;
                blood += 0.02 * raised;
            }
            // Brown more than red, unevenly, and a little lighter towards the border.
            let mottle = 0.8 + 0.25 * patches(seed, 0.45) + 0.1 * patches(seed, 1.6);
            let fade = 0.85 + 0.15 * smooth(r, 1., 0.35);
            g.melanin += s.dark * mottle * (0.55 * areola * fade + 0.2 * tint);
            g.blood += blood;
            g.height += height;
            bare = f64::max(bare, nipple);
        }
        (g, bare)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn chest(who: &str) -> (Body, Chest) {
        let body = Body::fit(&parse(who).unwrap()).unwrap();
        let chest = Chest::new(&body, body.person().request.face as i32);
        (body, chest)
    }

    #[test]
    fn adults_have_two_and_children_none() {
        for who in [
            "30y man 178cm 78kg",
            "30y woman 165cm 60kg",
            "45y man 185cm 118kg",
            "40y woman 160cm 92kg",
        ] {
            let (body, c) = chest(who);
            assert_eq!(c.sides.len(), 2, "{who}");
            let [l, r] = [&c.sides[0], &c.sides[1]];
            // The body is symmetric, and so are they.
            assert!(
                (l.centre[0] + r.centre[0]).abs() < 1. && (l.centre[2] - r.centre[2]).abs() < 1.,
                "{who}"
            );
            assert!(
                l.centre[0] > 40. && l.out[1] < -0.6,
                "{who} {:?} {:?}",
                l.centre,
                l.out
            );
            // Each lies on the surface.
            let near = body
                .vertices
                .iter()
                .map(|&p| length(sub(mul(p, 1000.), l.centre)))
                .fold(f64::MAX, f64::min);
            assert!(near < 8., "{who} {near}");
            assert!(l.glands.len() <= MOST_GLANDS);
        }
        for who in [
            "10y girl 140cm 33kg",
            "15y boy 170cm 55kg",
            "8y boy 128cm 26kg",
        ] {
            assert!(chest(who).1.sides.is_empty(), "{who}");
        }
    }

    #[test]
    fn a_man_s_nipple_lies_where_the_tapes_put_it() {
        let (body, c) = chest("30y man 178cm 78kg");
        let own: Vec<Point> = body.vertices.iter().map(|&p| mul(p, 1000.)).collect();
        let low = own.iter().map(|p| p[2]).fold(f64::MAX, f64::min);
        let high = own.iter().map(|p| p[2]).fold(f64::MIN, f64::max);
        let stature = high - low;
        let l = &c.sides[0];
        // In the men of ANSUR II the fullest point of the chest lies 0.084 of stature below the notch,
        // with a spread of 0.0096. The nipple lies near it, within two spreads.
        let below = low + NOTCH_MAN * stature - l.centre[2];
        assert!((0.0648..0.1032).contains(&(below / stature)), "{below}");
        // Inside the edge of the chest, outside the middle third.
        assert!((70.0..140.).contains(&l.centre[0]), "{:?}", l.centre);
    }

    #[test]
    fn the_areola_is_darker_than_the_skin_around_it_and_the_nipple_stands_out() {
        for who in ["30y man 178cm 78kg", "30y woman 165cm 60kg"] {
            let (_, c) = chest(who);
            let s = &c.sides[0];
            let inside = add(s.centre, mul(s.across, 0.6 * s.size.areola[0]));
            let outside = add(s.centre, mul(s.across, 1.8 * s.size.areola[0]));
            let (a, _) = c.at(inside, 0.38);
            let (b, _) = c.at(outside, 0.38);
            assert!(
                a.melanin > 0.1 && b.melanin == 0.,
                "{who} {} {}",
                a.melanin,
                b.melanin
            );
            let (top, bare) = c.at(s.centre, 0.38);
            assert!(
                top.height > 0.6 * s.size.height && bare == 1.,
                "{who} {}",
                top.height
            );
        }
    }
}
