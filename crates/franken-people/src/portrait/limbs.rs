//! Colour of the body away from the face, and the outline of the nails. Everything is read in
//! the rest frame in millimetres, where the hands hang and the palms face the thighs.
use super::{
    micro::{bell, noise, patches},
    pigment::{linear, measured, texture, tone},
};
use crate::{
    Body, Point, Tone,
    math::{mix, mul},
    shape::smooth,
};

/// Below this the hand begins.
const WRIST: Point = [423., -14., 930.];
/// Offset from the wrist, base knuckle distance and free length of each finger.
const RAYS: [Point; 4] = [
    [-32., 95., 80.],
    [-9., 98., 89.],
    [13., 95., 84.],
    [33., 87., 69.],
];
const FINGER_MM: [f64; 5] = [12.4, 10.0, 10.1, 9.45, 8.25];
/// Sideways offset and reach forward of each toe, then its root, half width and half height.
const TOES: [[f64; 5]; 5] = [
    [-33., 196., 154., 13.3, 15.4],
    [-7., 197., 155., 10., 11.8],
    [14., 189., 152., 8.65, 10.7],
    [32., 179., 148., 7.34, 9.8],
    [47., 165., 143., 6.54, 8.7],
];

/// A place on a finger or a toe. Lengths are in half widths of the digit.
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    /// Distance back from the tip.
    back: f64,
    /// Position from one side of the digit to the other, from -1 to 1.
    across: f64,
    /// How far the skin faces the nail side. Negative on the pad.
    dorsal: f64,
    /// Share of the digit's free length from its root, one at the tip.
    along: f64,
    /// The same share for its two joints. The thumb has one phalanx fewer, so its knuckle counts.
    joints: [f64; 2],
    /// Length of the nail.
    nail: f64,
    /// Free length of the digit in millimetres.
    length: f64,
    finger: bool,
}

/// Distance from the middle of a fold in millimetres, its half width and its depth.
type Fold = (f64, f64, f64);

impl Place {
    /// The folds over the joints and below them, and how far the skin faces the nail side.
    pub(super) fn folds(&self) -> ([Fold; 7], [Fold; 5], f64) {
        let from = |joint: f64| (self.along - joint) * self.length;
        let bow = self.across * self.across;
        let palm = smooth(-self.dorsal, 0.05, 0.5);
        let [first, last] = self.joints;
        let much = if self.finger { 1. } else { 0.5 };
        let over = |joint, at: f64, size| (from(joint) - at * (1. + 0.35 * bow), 0.36, much * size);
        let under = |joint, at: f64, size| (from(joint) - at - 1.3 * bow, 0.42, much * palm * size);
        (
            [
                over(first, -3.7, 0.4),
                over(first, -2., 0.75),
                over(first, -0.4, 1.),
                over(first, 1.3, 0.85),
                over(first, 3., 0.45),
                over(last, -0.7, 0.7),
                over(last, 0.8, 0.55),
            ],
            [
                under(first, 0., 1.),
                under(first, 2.7, 0.5),
                under(last, 0., 0.9),
                under(last, 1.6, 0.3),
                under(0., 1.5, 0.8),
            ],
            smooth(self.dorsal, 0.2, 0.75),
        )
    }
    /// How far inside the outline of the nail plate, or outside it when negative.
    /// These are the outlines that `nail` in `tools/sculpt/extremities.py` raises.
    pub(super) fn plate(&self) -> f64 {
        let a = self.across.abs();
        let edge =
            0.61 + 0.046 * bell(self.back, 0.68, 0.44) - 0.16 * smooth(self.back, 1.1, self.nail);
        (edge - a)
            .min(self.back - self.free_edge())
            .min(self.root() - self.back)
            .min(self.dorsal)
    }
    fn free_edge(&self) -> f64 {
        0.19 + 0.36 * self.across.powi(2)
    }
    fn root(&self) -> f64 {
        self.nail - 0.57 * self.across.powi(2)
    }
}

fn finger_axis(i: usize, t: f64) -> Point {
    let (y, drop, lateral) = if i == 0 {
        (-26. - 42. * t, 31. + 77. * t, -9. - 18. * t)
    } else {
        let [y, base, length] = RAYS[i - 1];
        (
            y + (i as f64 - 2.3) * 2.8 * t,
            base + length * t,
            -4. * t * t,
        )
    };
    [
        WRIST[0] + 0.23 * drop + lateral,
        WRIST[1] + y - 0.035 * drop,
        WRIST[2] - drop,
    ]
}

/// Ends of the four metacarpal rays in the skin chart, in millimetres.
pub(super) fn knuckles() -> [Point; 4] {
    std::array::from_fn(|i| finger_axis(i + 1, 0.))
}

fn on_finger(p: Point) -> Option<Place> {
    let sign = p[0].signum();
    let x = p[0].abs();
    (0..5)
        .filter_map(|i| {
            let (root, tip) = (finger_axis(i, 0.), finger_axis(i, 1.));
            let along = (p[2] - root[2]) / (tip[2] - root[2]);
            if !(0.0..1.03).contains(&along) {
                return None;
            }
            let mut c = finger_axis(i, along);
            if i == 0 {
                c[0] -= 3. * smooth(p[2], 829., 864.);
                c[1] -= 7. * smooth(p[2], 829., 861.);
            }
            let k = FINGER_MM[i];
            let (dx, dy) = (x - c[0], (p[1] - c[1]) / 0.924);
            let r = dx.hypot(dy);
            // The nail of the thumb faces forward. The others face out from the back of the hand.
            let (cs, sn) = if i == 0 { (0.28, -0.96) } else { (1., 0.) };
            (r < 1.6 * k).then(|| {
                let (u, v) = (dx / r.max(1e-6), dy / r.max(1e-6));
                let place = Place {
                    back: ((p[2] - tip[2]) / k).max(0.),
                    across: sign * (v * cs - u * sn),
                    dorsal: u * cs + v * sn,
                    along,
                    joints: if i == 0 { [0.35, 0.7] } else { [0.48, 0.76] },
                    nail: if i == 0 { 1.32 } else { 1.51 },
                    length: root[2] - tip[2],
                    finger: true,
                };
                (r / k, place)
            })
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|a| a.1)
}

fn on_toe(p: Point) -> Option<Place> {
    let d = -p[1];
    TOES.iter()
        .enumerate()
        .filter_map(|(i, &[offset, tip, root, w, h])| {
            let along = (d - root) / (tip - root);
            if !(0.0..1.03).contains(&along) {
                return None;
            }
            let x = p[0].abs() - (101. + offset - 2.4 * smooth(d, 143., 196.));
            let z = p[2] - h * (1.025 + 0.2 * (1. - along) + 0.11 * bell(along, 0.37, 0.17));
            let (u, v) = (x / w, z / h);
            // Undo the squared-off section of the authored toe.
            let round = |a: f64, k: f64| a.abs().powf(1. / k).copysign(a);
            let (a, b) = (round(u, 0.89), round(v, 0.81));
            let r = a.hypot(b).max(1e-6);
            (u.hypot(v) < 1.7).then(|| {
                let place = Place {
                    back: ((tip - d) / w).max(0.),
                    across: a / r,
                    dorsal: b / r,
                    along,
                    joints: [0.42, 0.7],
                    nail: if i == 0 { 1.22 } else { 0.97 },
                    length: tip - root,
                    finger: false,
                };
                (u.hypot(v), place)
            })
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|a| a.1)
}

/// The finger or toe that holds a rest point, if one does.
pub(super) fn digit(p: Point) -> Option<Place> {
    if p[2] < 60. && p[1] < -140. {
        on_toe(p)
    } else if p[2] < 905. && p[0].abs() > 330. {
        on_finger(p)
    } else {
        None
    }
}

/// Colour of light that has passed through thin skin, before it fades with depth. The lightest is
/// fitted to diffusion through 2 to 3 mm, where 11 to 20 percent of red light and 0.5 to 2 percent
/// of green come out. The renderer adds it without regard to the surface colour, so it carries the
/// pigment that the light has crossed. Each darker tone lets through its own share.
pub(super) fn glow(tone: Tone) -> Point {
    match tone {
        Tone::Light => [0.24, 0.018, 0.01],
        Tone::Warm => [0.19, 0.012, 0.0055],
        Tone::Brown => [0.1, 0.0048, 0.0017],
        Tone::Deep => [0.041, 0.0018, 0.0008],
    }
}

/// Colours that the face does not have.
pub(super) struct Limbs {
    /// Skin of the palms and soles, which holds little pigment.
    palm: Point,
    /// The bed seen through the plate, and the plate where it leaves the finger.
    bed: Point,
    free: Point,
    /// How much the sun and pressure darken the outer skin.
    pigment: f64,
}

impl Limbs {
    pub(super) fn new(body: &Body) -> Self {
        // Pads of the fingers in the same measurements, a little less red for the whole palm.
        let (palm, pigment) = match body.appearance().tone {
            Tone::Light => ([63., 15., 17.], 1.),
            Tone::Warm => ([62., 14.5, 19.], 1.1),
            Tone::Brown => ([60., 13.5, 20.5], 1.3),
            Tone::Deep => ([57., 13., 21.], 1.4),
        };
        let palm = measured(palm);
        let skin = measured(tone(body.appearance().tone));
        Self {
            palm: mul(palm, 1. / texture()),
            // The plate has no pore tile. A little of the skin's pigment lies in the bed.
            bed: mix(palm, skin, 0.35),
            free: mix(palm, linear([226., 214., 196.]), 0.75),
            pigment,
        }
    }

    /// Skin colour below the neck. `skin` is the even tone, in linear light, and `out` the
    /// direction the surface faces.
    pub(super) fn skin(&self, skin: Point, p: Point, out: Point) -> Point {
        let [x, y, z] = [p[0].abs(), p[1], p[2]];
        let side = out[0] * p[0].signum();
        let digit = digit(p);
        let hand = smooth(z, 935., 905.) * smooth(x, 330., 350.);
        // The palm faces the thigh. The heel, ball and toe pads carry the ground.
        let palm = hand * smooth(-side, 0.05, 0.62);
        let sole = smooth(z, 34., 8.) * smooth(-out[2], 0.15, 0.7);
        let bare = palm.max(sole);

        // Folded, rubbed skin over a joint is darker and redder than its surroundings.
        let elbow = bell(z, 1149., 27.) * bell(x, 332., 30.) * smooth(out[1], 0.1, 0.8);
        let knee = bell(z, 497., 36.) * bell(x, 101., 34.) * smooth(-out[1], 0.2, 0.85);
        let mut joint = 0.6 * elbow + 0.36 * knee;
        let mut tip = 0.;
        if let Some(d) = digit {
            let back = smooth(d.dorsal, 0.1, 0.8);
            let [first, last] = d.joints;
            let fold = bell(d.along, first, 0.085) + 0.7 * bell(d.along, last, 0.05);
            joint += if d.finger { 0.95 * back * fold } else { 0. };
            tip = smooth(d.back, 2.2, 0.4) * (1. - 0.4 * back);
        }
        joint += hand * smooth(side, 0.2, 0.8) * 0.55 * bell(z, 846., 10.);
        let heel = smooth(z, 60., 18.) * smooth(y, 18., 48.);
        let ankle = bell(z, 78., 16.) * smooth(side.abs(), 0.45, 0.9);

        // Blood lies unevenly under the skin over a hand's breadth. The neck keeps the tone of
        // the head it meets.
        let below = smooth(z, 1535., 1430.);
        let patch = |k: f64| 1.6 * below * patches(p, k);
        let flush = 0.15 * patch(0.011) + 0.12 * patch(0.027) + 0.08 * patch(0.055);
        let red = 0.55 * joint + 0.6 * tip + 0.45 * heel + 0.3 * ankle + flush;
        // Forearms, shins and the backs of the hands see more sun than the trunk.
        let forearm = smooth(z, 1190., 1090.) * smooth(x, 255., 290.);
        let shin = smooth(z, 470., 380.);
        let sun = 0.75 * forearm * smooth(side, -0.7, 0.6) + 0.35 * shin;
        let dark = self.pigment * (0.16 * joint + 0.11 * sun + 0.05 * patch(0.018).max(0.));

        let base = mix(skin, self.palm, 0.8 * bare);
        let red = red.clamp(-0.3, 1.1);
        let shade = 1. - dark.clamp(0., 0.42);
        [
            // Nothing reflects more light than falls on it, and viewers refuse a colour that does.
            (base[0] * shade * (1. + 0.02 * red)).min(1.),
            base[1] * shade.powf(1.25) * (1. - 0.21 * red),
            base[2] * shade.powf(1.4) * (1. - 0.24 * red),
        ]
    }

    /// Colour of a nail plate at a rest point inside its outline.
    pub(super) fn nail(&self, p: Point) -> Point {
        let Some(d) = digit(p) else {
            return self.bed;
        };
        let a = d.across;
        // The pale half moon shows on the thumb and big toe, and less on the other fingers.
        let moon = smooth(
            d.back,
            d.nail - 0.42 + 0.9 * a * a,
            d.nail - 0.30 + 0.9 * a * a,
        );
        let free = smooth(d.back, d.free_edge() + 0.17, d.free_edge() + 0.09);
        // The bed is redder just behind the free edge.
        let band = bell(d.back, d.free_edge() + 0.26, 0.09);
        // Skin overlaps the sides and the root, and shades them.
        let rim = smooth(d.plate(), 0.075, 0.);
        let sides = rim * smooth(d.back, d.free_edge() + 0.02, d.free_edge() + 0.2);
        let bed = [
            self.bed[0],
            self.bed[1] * (1. - 0.10 * band),
            self.bed[2] * (1. - 0.12 * band),
        ];
        // A toenail is thicker, kept short, and hides more of what lies below it.
        let broad = d.nail < 1.4 && d.nail > 1.;
        let moon = moon
            * if broad {
                0.36
            } else if d.finger {
                0.27
            } else {
                0.08
            };
        let free = free * if d.finger { 0.72 } else { 0.34 };
        let c = mix(mix(bed, self.free, moon), self.free, free);
        let ridge = 1. + 0.018 * noise(a * 17., d.back * 0.7, 2048);
        // The skin around it is dimmed by the mean of its own colour map.
        mul(c, 0.86 * ridge * (1. - 0.36 * sides))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CIELAB under D65 of skin seen through the pore tile, with its shine.
    fn seen(c: Point) -> Point {
        let [r, g, b] = c.map(|v| v * texture());
        let f = |v: f64| (v + 0.0278).cbrt();
        let x = f((0.412_456 * r + 0.357_576 * g + 0.180_438 * b) / 0.950_47);
        let y = f(0.212_673 * r + 0.715_152 * g + 0.072_175 * b);
        let z = f((0.019_334 * r + 0.119_192 * g + 0.950_304 * b) / 1.088_83);
        [116. * y - 16., 500. * (x - y), 200. * (y - z)]
    }

    /// Means and standard deviations of 187 people, Xiao et al. (2017), table 2.
    #[test]
    fn fair_skin_has_the_colour_that_people_have() {
        type Region = (&'static str, [Point; 2], Point, Point);
        let regions: [Region; 4] = [
            (
                "forehead",
                [[-40., -130., 1720.], [40., -60., 1750.]],
                [59.2, 11.6, 15.1],
                [5.1, 2.8, 2.3],
            ),
            (
                "cheek",
                [[35., -110., 1640.], [60., -30., 1665.]],
                [59.6, 11.8, 14.6],
                [5.5, 3.1, 2.6],
            ),
            (
                "back of hand",
                [[440., -45., 860.], [480., 40., 900.]],
                [60.1, 7.4, 14.7],
                [5.5, 1.9, 2.4],
            ),
            (
                "inner arm",
                [[300., -80., 1000.], [385., 60., 1080.]],
                [63., 5.6, 14.],
                [5.5, 1.9, 2.9],
            ),
        ];
        let body = Body::fit(&crate::parse(crate::EXAMPLE_ADULT).unwrap()).unwrap();
        let body = body.with_appearance(crate::Appearance {
            tone: Tone::Light,
            ..crate::Appearance::default()
        });
        let (limbs, skin) = (Limbs::new(&body), super::super::pigment::Skin::new(&body));
        let basis = crate::basis::Basis::get().unwrap();
        let points: Vec<_> = basis.points.iter().map(|&p| mul(p, 1000.)).collect();
        let out = crate::math::normals(&points, &basis.faces);
        let plain = crate::portrait::pack::Landmark {
            height_mm: -20.,
            recess: 0.,
        };
        for (name, [lo, hi], mean, spread) in regions {
            let (mut sum, mut count) = ([0.; 3], 0.);
            for (p, n) in points.iter().zip(&out) {
                let facing = match name {
                    "back of hand" => n[0] > 0.5,
                    "inner arm" => n[0] < -0.5,
                    _ => n[1] < -0.3,
                };
                if facing && (0..3).all(|k| p[k] > lo[k] && p[k] < hi[k]) {
                    let even = skin.at(super::super::pigment::Surface::Face, *p, plain);
                    let c = seen(if p[2] < 1500. {
                        limbs.skin(even, *p, *n)
                    } else {
                        even
                    });
                    sum = std::array::from_fn(|k| sum[k] + c[k]);
                    count += 1.;
                }
            }
            assert!(count > 5., "{name} {count}");
            let lab = mul(sum, 1. / count);
            println!("{name} {count} {lab:.1?} {mean:?}");
            for k in 0..3 {
                assert!(
                    (lab[k] - mean[k]).abs() < spread[k],
                    "{name} {lab:.1?} against {mean:?}"
                );
            }
        }
    }

    #[test]
    fn no_skin_reflects_more_light_than_falls_on_it() {
        let body = crate::Body::fit(&crate::parse("35y man 180cm 80kg").unwrap()).unwrap();
        let points = &crate::basis::Basis::get().unwrap().points;
        for tone in [Tone::Light, Tone::Warm, Tone::Brown, Tone::Deep] {
            let body = body.clone().with_appearance(crate::Appearance {
                tone,
                ..Default::default()
            });
            let (limbs, skin) = (Limbs::new(&body), super::super::pigment::Skin::new(&body));
            let plain = super::super::pack::Landmark {
                height_mm: -20.,
                recess: 0.,
            };
            for (p, out) in points
                .iter()
                .zip([[-1., 0., 0.], [0., -1., 0.], [1., 0., 0.]].iter().cycle())
            {
                let p = mul(*p, 1000.);
                let even = skin.at(super::super::pigment::Surface::Face, p, plain);
                let c = limbs.skin(even, p, *out);
                assert!(
                    c.iter().all(|c| (0.0..=1.).contains(c)),
                    "{tone:?} {p:?} {c:?}"
                );
            }
        }
    }

    #[test]
    fn every_nail_lies_on_its_own_digit() {
        let points = &crate::basis::Basis::get().unwrap().points;
        let mut seen = std::collections::BTreeMap::new();
        for p in points.iter().map(|&p| mul(p, 1000.)) {
            if let Some(d) = digit(p).filter(|d| d.plate() > 0.) {
                // One group for each side and digit, found by where its nail lies.
                let near = if d.finger {
                    (0..5)
                        .min_by(|&a, &b| {
                            let gap =
                                |i| crate::math::dist(finger_axis(i, 1.), [p[0].abs(), p[1], p[2]]);
                            gap(a).total_cmp(&gap(b))
                        })
                        .unwrap()
                } else {
                    (0..5)
                        .min_by(|&a, &b| {
                            let gap = |i: usize| (p[0].abs() - 98.6 - TOES[i][0]).abs();
                            gap(a).total_cmp(&gap(b))
                        })
                        .unwrap()
                };
                *seen.entry((d.finger, near, p[0] > 0.)).or_insert(0) += 1;
            }
        }
        assert_eq!(seen.len(), 20, "{seen:?}");
        for (key, n) in &seen {
            assert!(*n >= 40, "{key:?} {n}");
        }
    }
}
