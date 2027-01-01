//! Lips, mouth corners and chin. The two lips have a front, a rim and an inner wall. Their share of
//! the jaw tells them apart, so an action can move one lip, or both together without crossing them.
//! A lip that is stretched gets thinner, and one that is gathered gets fuller.
use super::{
    Base, Kind, lids,
    skin::{Field, Pull, give, line, pull, reach},
};
use crate::{
    Point,
    math::{cross, dot, mul, sub},
    portrait::noise,
    shape::{bump, smooth},
};
use std::f64::consts::TAU;

/// Actions of one side still move the lips this far across the middle.
pub(super) const ACROSS: f64 = 22.;
/// Distance of the corners from the middle.
const CORNER: f64 = 23.3;

/// Height of the line where the lips meet, as in tools/sculpt/oral.py.
fn seam(x: f64) -> f64 {
    let r = x.hypot(1.32);
    1618.89 + 0.62 * bump(r, 9.4, 6.3) - 0.49 * bump(x, 0.5, 4.74) - 0.0006 * r * r
        + 0.011 * x
        + 0.41 * bump(x, 17.1, 7.3)
        - 0.21 * bump(x, -15., 6.7)
}

/// Distance outward from the fold between the nose and the corner of the mouth.
fn beside_fold(r: f64, z: f64) -> f64 {
    r - (21.35 + 0.64 * (1647. - z) - 0.0108 * (1638. - z).powi(2))
}

/// A place on the resting face. `r` grows towards the acting side.
#[derive(Clone, Copy)]
struct Place {
    r: f64,
    z: f64,
    /// Height over the seam.
    d: f64,
    /// 0 on the upper lip and 1 on the lower.
    low: f64,
}

/// Pulls on both lips and the skin around them, then on each lip alone.
struct Pulls {
    both: &'static [Pull],
    upper: &'static [Pull],
    lower: &'static [Pull],
}

fn pulls(kind: Kind) -> Pulls {
    let (both, upper, lower): (&[Pull], &[Pull], &[Pull]) = match kind {
        // Most of the rise comes from beside the mouth. A gentler
        // pull travels up the cheek. The lid has its own action.
        Kind::CornerUp => (
            &const {
                [
                    pull([27., 1617.], [20., 25., 20., 27.], [9.3, 8.7]),
                    pull([39., 1649.], [21., 23., 24., 21.], [0.6, 2.9]),
                ]
            },
            &[],
            &[],
        ),
        Kind::CornerDown => (
            &const { [pull([25., 1616.], [14., 16., 25., 12.], [0.7, -5.6])] },
            &[],
            &[],
        ),
        Kind::Dimple => (
            &const { [pull([26., 1618.], [19., 12., 15., 15.], [2.8, 0.5])] },
            &[],
            &[],
        ),
        Kind::Stretch => (
            &const { [pull([25., 1615.], [25., 23., 19., 18.], [6.6, -1.1])] },
            &[],
            &[],
        ),
        Kind::LipUp => (
            &const { [pull([17., 1645.], [7., 9., 12., 10.], [0.5, 1.8])] },
            &const { [pull([10., 1622.], [13., 13., 12., 17.], [0.4, 4.4])] },
            &[],
        ),
        Kind::LipDown => (
            &[],
            &[],
            &const { [pull([10., 1613.], [13., 12., 17., 12.], [0.9, -4.8])] },
        ),
        Kind::ChinUp => (
            &const { [pull([0., 1598.], [25., 25., 17., 25.], [0., 4.4])] },
            &[],
            &[],
        ),
        _ => (&[], &[], &[]),
    };
    Pulls { both, upper, lower }
}

fn sum(pulls: &[Pull], r: f64, z: f64, by: f64, d: &mut [f64; 2]) {
    for p in pulls {
        let w = by * reach(p, r, z);
        d[0] += w * p.by[0];
        d[1] += w * p.by[1];
    }
}

/// How far a place goes outward and up.
fn flow(kind: Kind, p: Place) -> [f64; 2] {
    let Place { r, z, d, low } = p;
    let set = pulls(kind);
    let mut by = [0.; 2];
    sum(set.both, r, z, 1., &mut by);
    // One lip alone cannot leave the other where they join.
    let free = smooth(r.abs(), CORNER, 13.);
    sum(set.upper, r, z, free * (1. - low), &mut by);
    sum(set.lower, r, z, free * low, &mut by);
    // Openings follow an even arch from corner to corner.
    let t = r / 22.6;
    let arch = (1. - t * t).max(0.).powf(1.3);
    // The red part of a lip goes as one. The skin beyond it takes up the difference.
    let above = (1. - low) * smooth(d, 22., 8.5);
    let below = low * smooth(-d, 24., 9.);
    // The resting lips fit each other with a dip in the middle. It evens out when they part.
    let level = 0.8 * low * bump(r, 0., 5.) * smooth(-d, 14., 1.5);
    // The squeeze eases off from the middle outwards. A lip thickens by it, so a sudden end would
    // leave a step in the skin. A wider one presses the lips into each other at the corners.
    let gather = |share: f64| {
        // Keep the squeeze on the lips. Beyond the corners let the cheek
        // take up the pull over a longer distance, including on a jaw that
        // narrows quickly below the mouth.
        let width = r.abs() / 33.7;
        let fade = width.powi(4);
        let cheek = smooth(r.abs(), 23., 34.);
        let taper = fade + cheek * (width.powi(3) - fade);
        -share * r * (-taper).exp() * smooth(d.abs(), 30., 8.)
    };
    match kind {
        Kind::CornerUp => {
            // Both lips carry the middle with a raised corner. Share
            // the load across the midline so a half smile still has a
            // quiet side. Taper before reaching the lower eyelid.
            let centre = smooth(r, -15., 15.) * smooth(r.abs(), 22., 14.) * bump(r, 0., 8.);
            let strip = centre * bump(d, 0., if d < 0. { 22. } else { 27. });
            by[1] += 3.5 * strip;
            by[0] -= 0.02 * strip * r;
            let keep = smooth(lids::clear_of(1., r, z), 1., 21.);
            by = by.map(|b| b * keep);
        }
        Kind::ChinUp => by[1] *= smooth(d, 16., 1.),
        Kind::LipDown => by[1] += 0.5 * level,
        Kind::Part => by[1] += arch * (1.5 * above - 4. * below) + level,
        Kind::Pucker => by[0] += gather(0.355),
        Kind::Funnel => {
            by[0] += gather(0.2);
            by[1] += arch * (3. * above - 3.8 * below) + level;
        }
        Kind::Press => {
            by[1] -= 0.36 * d * smooth(d.abs(), 12., 2.5) * smooth(r.abs(), 25., 13.);
        }
        _ => {}
    }
    by
}

/// Lines that run into gathered lips. They fan out from the mouth, and each has its own depth and
/// length. On the lower lip they end above the fold over the chin.
fn pucker_lines(x: f64, d: f64) -> f64 {
    const APART: f64 = 3.3;
    let (h, row) = if d > 0. { (d, 3.5) } else { (-d, 9.5) };
    let varied = |s: f64, row: f64| noise(s, row, 2048);
    let fan = x / (1. + 0.022 * h);
    let s = fan + 1.1 * varied(fan / 4.3 + 40., row);
    let own = 0.5 + 0.5 * varied(s / APART + 70., row + 18.);
    let end = if d > 0. { 9.5 + 6. * own } else { 8. };
    // Narrow grooves with broad ridges between them. The mean is zero, so no lip gains by them.
    let groove = (0.5 + 0.5 * (TAU * s / APART).cos()).powi(2) - 0.375;
    let along = smooth(h, 0.8, 3.5) * smooth(h, end, end - 5.);
    0.2 * (0.25 + 0.75 * own) * groove * along * smooth(x.abs(), 20., 11.)
}

/// Depth that an action adds at `x` from the middle. Forward is negative.
fn relief(kind: Kind, x: f64, p: Place) -> f64 {
    let Place { r, z, d, low } = p;
    let side = beside_fold(r, z);
    let height = smooth(z, 1606., 1624.) * smooth(z, 1648., 1637.);
    // The fold deepens and the cheek swells over it.
    let fold = |deep: f64, swell: f64| {
        height * (deep * bump(side, -0.4, 3.) - swell * bump(side, 9.5, 7.5))
    };
    // The resting corner ends in a short crease, which opens when the lips gather.
    let crease = bump(r, 27.5, 5.6) * bump(d, -0.2, 1.8) * smooth(r.abs(), 25., 21.);
    // Lips come forward with an easy slope below the nose.
    let lips = |wide: f64, tall: f64| {
        bump(r, 0., wide) * bump(d, 0., if d > 0. { tall + 2. } else { tall })
    };
    match kind {
        Kind::CornerUp => {
            let corner = bump(r, 27.5, 3.4) * bump(d, 0.3, 4.2);
            let cheek = height * (0.5 * bump(side, -0.4, 5.) - 1.35 * bump(side, 9.5, 7.5));
            let carry = bump(r, 0., 14.)
                * bump(d, 2., 12.)
                * smooth(r, -16., 16.)
                * smooth(r.abs(), 22., 15.);
            let philtrum = bump(r, 4.8, 3.8) * bump(d, 12., 5.8);
            cheek + 1.04 * corner - 0.18 * carry + 0.16 * philtrum
        }
        Kind::LipUp => fold(0.8, 0.7),
        Kind::CornerDown => {
            let run = r - 27.2 - 0.2 * (1617. - z);
            0.9 * line(run, 1.7) * smooth(z, 1598., 1607.) * smooth(z, 1619., 1614.)
        }
        Kind::Dimple => {
            4.2 * bump(r, 28.6, 2.7) * bump(d, 0.2, 4.4) - 1.1 * bump(r, 36., 5.) * bump(d, 0., 9.)
        }
        Kind::Stretch => 0.8 * bump(r, 27., 4.) * bump(d, 0., 6.),
        Kind::LipDown => -0.7 * low * bump(r, 9., 9.) * bump(d, -4., 3.5),
        Kind::Pucker => pucker_lines(x, d) - 5.6 * lips(21., 12.) - 1.2 * crease,
        Kind::Funnel => {
            // The rims turn out furthest.
            let rim = 1.3 * bump(d, -2.5, 2.6) * bump(r, 0., 16.);
            -rim - 5.2 * lips(20., 12.) - 0.8 * crease
        }
        Kind::Press => {
            let rim = 1.3 * bump(d, 0., 3.6) - 0.9 * bump(d.abs(), 9.5, 3.4);
            rim * smooth(r.abs(), 27., 14.)
        }
        Kind::ChinUp => {
            // The chin gathers into small pits.
            let pits = noise(r / 2.7 + 40., z / 2.7, 2048);
            let chin = bump(r, 0., 13.) * bump(z, 1590., 9.);
            (0.55 * pits - 1.1) * chin + 0.7 * bump(r, 0., 15.) * line(z - 1605., 2.2)
        }
        _ => 0.,
    }
}

/// The two lips at rest, upper before lower, over the plane of the face.
pub(super) struct Lips {
    /// Depth of the inner wall behind the smoothed face.
    wall: [Field; 2],
    /// Share of the jaw in the front.
    share: [Field; 2],
}

impl Lips {
    /// From points of the resting skin and mouth, each with its share of the jaw.
    pub(super) fn new(points: &[(Point, bool, f64)], relaxed: &Field) -> Self {
        let field = |lower: bool, inner: bool| {
            let near = points.iter().filter_map(|&([x, y, z], inside, jaw)| {
                let d = z - seam(x);
                let behind = y - relaxed.at([x, z]);
                let wall = inside && (4.5..14.).contains(&behind) && d.abs() > 1.2;
                let front = !inside && behind < 3.;
                let here = if inner { wall } else { front };
                (here && (d < 0.) == lower && x.abs() < 33. && d.abs() < 16.)
                    .then_some(([x, z], if inner { behind } else { jaw }))
            });
            let passes = if inner { 6 } else { 2 };
            Field::new([-36., 1594.], 0.75, [96, 66], passes, near)
        };
        Self {
            wall: [false, true].map(|lower| field(lower, true)),
            share: [false, true].map(|lower| field(lower, false)),
        }
    }

    /// Value of a field on a lip, at the nearest place that has one. Heights over and under the
    /// seam are read up to `most`.
    fn at(fields: &[Field; 2], x: f64, d: f64, low: f64, most: [f64; 2]) -> f64 {
        let x = x.clamp(1. - CORNER, CORNER - 1.);
        let of = |lower: usize, d: f64| fields[lower].at([x, seam(x) + d]);
        (1. - low) * of(0, d.clamp(1.5, most[0])) + low * of(1, d.clamp(-most[1], -1.5))
    }

    /// Share of the jaw that a lip takes as a whole. The upper lip takes that of its rim.
    fn share(&self, x: f64, d: f64, low: f64) -> f64 {
        Self::at(&self.share, x, d, low, [3., 13.])
    }

    /// Where the lips touch and where they join, both have the same wall, so that they stay
    /// together.
    fn wall(&self, x: f64, d: f64, low: f64) -> f64 {
        let own = Self::at(&self.wall, x, d, low, [14.; 2]);
        let both = Self::at(&self.wall, x, 0., 0.5, [14.; 2]);
        let one = smooth(d.abs(), 5., 1.).max(smooth(x.abs(), 15., 21.));
        own + one * (both - own)
    }
}

/// What the fit of one person does around the mouth.
pub(crate) struct Fit<'a> {
    /// Takes a point of the authored head to its place in the person.
    seat: Box<dyn Fn(Point) -> Point + 'a>,
    /// Hinge of the jaw of the person.
    jaw: Point,
    /// Fitted depth and height, in rows, of a step in depth and of one in height on the lips.
    step: [[f64; 2]; 2],
    /// Fitted volume of a cubic millimetre.
    size: Field,
}

impl<'a> Fit<'a> {
    pub(crate) fn new(seat: impl Fn(Point) -> Point + 'a, jaw: Point) -> Self {
        let steps = |at: Point| {
            [0, 1, 2].map(|i| {
                let [mut a, mut b] = [at; 2];
                a[i] -= 2.;
                b[i] += 2.;
                mul(sub(seat(b), seat(a)), 0.25)
            })
        };
        let [_, back, up] = steps([0., -95., 1618.]);
        let cells = (0..36 * 29).map(|k| {
            let [x, z] = [
                -35. + 2. * f64::from(k % 36),
                1591. + 2. * f64::from(k / 36),
            ];
            let [a, b, c] = steps([x, -92., z]);
            ([x, z], dot(a, cross(b, c)))
        });
        Self {
            jaw,
            step: [[back[1], up[1]], [back[2], up[2]]],
            size: Field::new([-36., 1590.], 2., [36, 29], 0, cells),
            seat: Box::new(seat),
        }
    }

    pub(crate) fn margin(&self, x: f64) -> Point {
        (self.seat)([x, -94. + 0.013 * x * x, seam(x)])
    }

    pub(crate) fn jaw(&self) -> Point {
        self.jaw
    }

    /// Undo a vertex's share of the jaw rotation on a displacement.
    /// The weighted rotation in the depth-height plane is a scaled
    /// rotation. Its transpose alone would shorten the displacement.
    pub(crate) fn before_jaw(own: f64, (sin, cos): (f64, f64), [x, y, z]: Point) -> Point {
        let (a, b) = (1. - own + own * cos, own * sin);
        let n = a * a + b * b;
        [x, (a * y + b * z) / n, (a * z - b * y) / n]
    }

    /// The authored point that the fit takes to a place in the person, found from one nearby.
    fn unseat(&self, to: Point, mut near: Point) -> Point {
        let f = self.step;
        let n = f[0][0] * f[1][1] - f[0][1] * f[1][0];
        for _ in 0..4 {
            let [x, deep, high] = sub(to, (self.seat)(near));
            near[0] += x;
            near[1] += (f[1][1] * deep - f[0][1] * high) / n;
            near[2] += (f[0][0] * high - f[1][0] * deep) / n;
        }
        near
    }

    /// How much the fit alone swells what goes from one place to another.
    fn swell(&self, from: [f64; 2], to: [f64; 2]) -> f64 {
        self.size.at(to) / self.size.at(from)
    }
}

/// The jaw may open this far before sealed lips let go, in degrees.
pub(super) const SEALED_DEG: f64 = 6.;
/// Widest opening of the jaw, in degrees.
pub(super) const JAW_DEG: f64 = 32.;

/// Share of the jaw that sealed lips take.
const SEALED_SHARE: f64 = 0.36;

/// Share of the jaw that a place in a lip takes in the end. The joint alone would carry the inner
/// wall off with the gum, faster than the front. A lip slides over the gum down to the fold below
/// it, so its inside goes with its front. Sealed lips go together.
fn lip_goes(lips: &Lips, own: f64, [x, d, low]: [f64; 3], seal: bool) -> f64 {
    let slides = smooth(d.abs(), 15., 9.) * smooth(x.abs(), 24., 18.);
    let share = own + slides * (lips.share(x, d, low) - own);
    let held = smooth(d.abs(), 17., 4.) * smooth(x.abs(), 33., 22.);
    share
        + if seal {
            held * (SEALED_SHARE - share)
        } else {
            0.
        }
}

/// The lip slides over the teeth. The lower return of the lining is
/// attached beneath them. Carrying that return with a smile lifts it
/// through the base of the lateral incisor and canine.
fn free_lining([x, y, z]: Point, jaw: f64) -> f64 {
    let lower_arch = -81.4 + 0.026 * x * x;
    let attached = smooth(jaw, 0.74, 0.985)
        * smooth(y - lower_arch, -1.91, 2.17)
        * smooth(x.abs(), 20., 16.)
        * smooth(z, 1598., 1604.)
        * smooth(z, 1633., 1628.);
    1. - attached
}

/// Lips under a jaw that opens to `deg`. The joint moves the result, so this returns the place
/// that the joint takes to the right spot.
fn opened(base: &Base, at: Point, own: f64, fit: &Fit, deg: f64, seal: bool) -> Point {
    const H: f64 = 0.75;
    let [x, y, z] = at;
    let behind = y - base.relaxed.at([x, z]);
    let reach = smooth(behind, 23., 14.) * free_lining(at, own);
    let low = smooth(own, 0.14, 0.44);
    let goes = |own, z: f64| lip_goes(&base.lips, own, [x, z - seam(x), low], seal);
    let share = own + reach * (goes(own, z) - own);
    let (sin, cos) = deg.to_radians().sin_cos();
    let person = (fit.seat)(at);
    let arm = [person[1] - fit.jaw[1], person[2] - fit.jaw[2]];
    let turned = [cos * arm[0] - sin * arm[1], sin * arm[0] + cos * arm[1]];
    let to = [0, 1].map(|i| arm[i] + share * (turned[i] - arm[i]));
    // Undo what the joint does with the share that the point has.
    let [_, back, up] = Fit::before_jaw(own, (sin, cos), [0., to[0], to[1]]);
    let mut out = fit.unseat([person[0], fit.jaw[1] + back, fit.jaw[2] + up], at);
    // A lip that is drawn out in height gets thinner.
    let d = z - seam(x);
    let place = Place { r: x, z, d, low };
    if on_lip(place) > 0. {
        // The whole lip goes as its front does.
        let z = seam(x) + d.clamp(-LIP, LIP);
        let goes = |z: f64| goes(base.lips.share(x, z - seam(x), low), z);
        let grows = (goes(z + H) - goes(z - H))
            / ((fit.seat)([x, y, z + H])[2] - (fit.seat)([x, y, z - H])[2]);
        let share = goes(z);
        let (a, b) = (1. - share + share * cos, share * sin);
        let by = [turned[0] - arm[0], turned[1] - arm[1]];
        let volume = a * a + b * b + grows * (a * by[1] - b * by[0]);
        let free = smooth(x.abs(), 22., 16.);
        out[1] += reach * free * deeper(&base.lips, x, place, volume, behind);
    }
    out
}

/// Front of the teeth and gums behind the lips.
fn arch(x: f64) -> f64 {
    -86.3 + 0.0185 * x * x
}

/// Flesh keeps its volume. What a lip loses in area it gains in depth, outward from its wall.
/// `behind` is the depth of a point behind the smoothed face.
fn deeper(lips: &Lips, x: f64, p: Place, area: f64, behind: f64) -> f64 {
    // The fold between lip and gum lies against the bone. Only the skin in front of it goes along.
    let inside = smooth(behind, 1., 4.) * smooth(p.d.abs(), LIP, 11.);
    let on = on_lip(p) * (1. - inside);
    if on == 0. {
        return 0.;
    }
    on * (area.clamp(0.5, 2.).recip() - 1.) * (behind - lips.wall(x, p.d, p.low)).min(0.)
}

/// The same for skin that is drawn up from the wing of the nose, with the slopes of its motion.
pub(super) fn drawn_lip(
    base: &Base,
    side: f64,
    at: Point,
    by: impl Fn(f64, f64) -> [f64; 2],
) -> f64 {
    const H: f64 = 0.7;
    let [x, y, z] = at;
    let place = Place {
        r: x,
        z,
        d: z - seam(x * side),
        low: 0.,
    };
    if on_lip(place) == 0. {
        return 0.;
    }
    let wide = (by(x + H, z)[0] - by(x - H, z)[0]) / (2. * H);
    let tall = (by(x, z + H)[1] - by(x, z - H)[1]) / (2. * H);
    deeper(
        &base.lips,
        x * side,
        place,
        (1. + wide) * (1. + tall),
        y - base.relaxed.at([x * side, z]),
    )
}

/// How far a place goes in the plane of the face. A lip that gets longer also gets lower.
fn plane(kind: Kind, side: f64, at: f64, [r, z]: [f64; 2], low: f64) -> [f64; 2] {
    const H: f64 = 1.;
    let place = |r: f64| Place {
        r,
        z,
        d: z - seam(r * side),
        low,
    };
    let here = place(r);
    let flow = |p: Place| flow(kind, p).map(|by| at * by);
    let [out, up] = flow(here);
    let longer = (flow(place(r + H))[0] - flow(place(r - H))[0]) / (2. * H);
    let on = if gathers(kind) {
        on_lip(here)
    } else {
        close_to_lip(here)
    };
    let taller = on * ((1. + longer).max(0.3).powf(-0.5) - 1.);
    [out, up + taller * here.d]
}

/// Height of each lip, from the seam.
const LIP: f64 = 8.5;

/// 1 on the lips. It fades up to the base of the nose and down to the fold over the chin.
fn on_lip(p: Place) -> f64 {
    smooth(p.d.abs(), 24., LIP) * smooth(p.r.abs(), 33., 20.)
}

/// The same with a short fade, which ends before the fold between lip and gum.
fn close_to_lip(p: Place) -> f64 {
    smooth(p.d.abs(), 18., 9.5) * smooth(p.r.abs(), 33., 20.)
}

fn gathers(kind: Kind) -> bool {
    matches!(kind, Kind::Pucker | Kind::Funnel)
}

/// Hold the lining beside the premolar while the free corner gathers.
/// The outer cheek curves back just as far as the inner wall. Distinguish
/// them by depth behind the local skin, as when measuring the lips.
fn premolar_lining([x, y, z]: Point, behind: f64) -> f64 {
    smooth(behind, 3., 4.5)
        * smooth(x.abs(), 15.5, 22.)
        * smooth(y, -83., -74.)
        * smooth(z, 1597., 1605.)
        * smooth(z, 1634., 1628.)
}

/// Where a point of the skin, the lips or the wall of the mouth goes. `crossed` asks instead for
/// what both sides of a paired action do together beyond their own shapes.
pub(super) fn moved(
    base: &Base,
    kind: Kind,
    side: f64,
    strength: f64,
    at: Point,
    (jaw, fit): (f64, &Fit),
    crossed: bool,
) -> Point {
    const H: f64 = 0.7;
    let [x, y, z] = at;
    // The back of the mouth stays where it is.
    let front = base.relaxed.at([x, z]);
    let behind = y - front;
    let mut reach = smooth(behind, 23., 10.) * smooth(y, -24., -46.) * free_lining(at, jaw);
    if reach == 0. || !(1560. ..1690.).contains(&z) {
        return at;
    }
    let d = z - seam(x);
    let low = smooth(jaw, 0.14, 0.44);
    if matches!(kind, Kind::Seal | Kind::Jaw) {
        let seal = kind == Kind::Seal;
        let widest = if seal { SEALED_DEG } else { JAW_DEG };
        let near = d.abs() < 18. && x.abs() < 33. && y < -24.;
        return if near {
            opened(base, at, jaw, fit, strength * widest, seal)
        } else {
            at
        };
    }
    let mut whole = 1.;
    if kind == Kind::ChinUp {
        // The floor between lip and gum lies against the necks of the teeth, so the inside of the
        // lip goes less far.
        reach *= smooth(behind, 15., 3.);
        whole = 0.75 - 0.05 * low;
        // The raised seal compresses the roll above it. Let that strip
        // thicken by the full area change. Ease back to the cheek's
        // response at the corners and the fixed wall under the nose.
        let roll = smooth(d, 0.8, 3.5) * smooth(d, 12., 7.) * smooth(x.abs(), CORNER, 13.);
        whole += (1. - whole) * roll;
    }
    let gather = gathers(kind);
    if gather {
        reach *= 1. - premolar_lining(at, behind);
        // Coming forward around the teeth thickens a lip a little by itself.
        whole = 0.9;
    }
    // Gathered flesh evens out what happens to single rows of a lip.
    let high = if gather { 3. } else { H };
    let r = x * side;
    let here = Place { r, z, d, low };
    let go = |r: f64, z: f64| plane(kind, side, strength, [r, z], low);
    let slopes = |z: f64| {
        let slope = |a: [f64; 2], b: [f64; 2], h: f64| [0, 1].map(|i| (a[i] - b[i]) / (2. * h));
        let across = slope(go(r + H, z), go(r - H, z), H);
        let along = slope(go(r, z + high), go(r, z - high), high);
        let area = (1. + across[0]) * (1. + along[1]) - across[1] * along[0];
        (area, across[0] + along[1])
    };
    let to = |z: f64| {
        let [mut out, up] = go(r, z);
        if gather {
            // The cheeks beside the teeth stay outside them while the lips draw together.
            out *= smooth(behind, 22., 3.);
        }
        [x + reach * out * side, z + reach * up]
    };
    // The skin around a lip follows what its edge does.
    let edge = z - d + d.clamp(-LIP, LIP);
    let area = 1. + whole * (slopes(edge).0 - 1.);
    let area = area * fit.swell([x, edge], to(edge));
    let to = to(z);
    let roll = strength * relief(kind, x, here);
    let mut deep = roll + deeper(&base.lips, x, here, area, behind);
    if crossed {
        // The shapes of the two sides add. Each keeps the volume of a lip by itself, but where
        // both reach, their strains multiply: one side draws the middle out while the other
        // lowers it. A full smile on both sides lost a few percent of the upper lip that neither
        // side loses alone. This shape gives the lip back that depth. The other side stops where
        // its own shape stops.
        let other = |r: f64, z: f64| {
            if r > ACROSS {
                return [0.; 2];
            }
            let [out, up] = plane(kind, -side, strength, [-r, z], low);
            [-out, up]
        };
        let both = |r: f64, z: f64| {
            let (a, b) = (go(r, z), other(r, z));
            [a[0] + b[0], a[1] + b[1]]
        };
        let after = |go: &dyn Fn(f64, f64) -> [f64; 2]| {
            let slope = |a: [f64; 2], b: [f64; 2]| [0, 1].map(|i| (a[i] - b[i]) / (2. * H));
            let across = slope(go(r + H, edge), go(r - H, edge));
            let along = slope(go(r, edge + H), go(r, edge - H));
            let area = (1. + across[0]) * (1. + along[1]) - across[1] * along[0];
            let [out, up] = go(r, edge);
            let to = [x + reach * out * side, edge + reach * up];
            deeper(&base.lips, x, here, area * fit.swell([x, edge], to), behind)
        };
        let more = after(&both) - after(&go) - after(&other);
        return [x, y + reach * more, z];
    }
    // Cheeks and chin bulge where they are pushed together.
    if kind == Kind::CornerUp || kind == Kind::Stretch {
        let spread = if kind == Kind::CornerUp {
            // Carry the pad forward. A crease continuing all the way
            // up the cheek would pull a trough under the nose.
            deep -= 0.85
                * strength
                * bump(r, 34., 17.)
                * bump(z, 1642., 14.)
                * smooth(lids::clear_of(1., r, z), 1., 15.);
            5. - 4.45 * smooth(z, 1620., 1645.)
        } else {
            5.
        };
        let sinks = spread * (1. - close_to_lip(here)) * give(slopes(z).1);
        // Stretched skin sinks in, but its inside already lies on the teeth.
        deep += if sinks > 0. {
            sinks * smooth(behind, 6., 1.)
        } else {
            sinks
        };
    }
    if kind == Kind::CornerUp {
        // When the corner rises, the lower vestibule slides up beside
        // the canine. Keep the lining out in front of the flaring crown.
        deep -= 1.34 * strength * bump(r, 12., 7.) * bump(d, -13., 5.35) * smooth(behind, 6., 12.);
    }
    let mut follow = base.relaxed.at(to) - front;
    if gather {
        // Gathered corners come forward around the teeth.
        let teeth = arch(to[0]) - arch(x);
        follow += (0.7 + 0.3 * smooth(behind, 2., 9.)) * (teeth - follow).min(0.);
        // Beyond the corner there is one cheek. Let it follow the dental
        // arch and the broad roll of the mouth as a single sheet. Sampling
        // two lip walls out here copies the slit into the moving cheek.
        let cheek =
            smooth(r.abs(), 21.5, 24.5) * smooth(d.abs(), 16., 6.) * smooth(behind, 10., 3.);
        follow += cheek * (teeth - follow);
        deep += cheek * (roll - deep);
    }
    let mut result = [to[0], y + reach * (follow + deep), to[1]];
    if kind == Kind::Press {
        // Press the two rolls together without compressing the thin
        // gap at their seal. Depth alone cannot tell the banks apart.
        let edge = smooth(r.abs(), 22., 16.) * smooth(d.abs(), 4.5, 1.) * smooth(behind, 9., 5.);
        result[2] += 0.04 * strength * edge * (1. - 2. * smooth(jaw, 0.15, 0.50));
    }
    if kind == Kind::ChinUp {
        // The chin lifts the seal as a unit. Applying the cheek's
        // varying depth correction across both faces of this thin
        // fold drives the lower roll through the upper one.
        let seal =
            smooth(d.abs(), 1.53, 0.62) * smooth(behind, 9.5, 5.6) * smooth(r.abs(), 16.7, 10.8);
        let lift = go(r, z - d)[1];
        let forward = 0.75 * strength * bump(r, 0., 15.);
        result[1] += (y - forward - result[1]) * seal;
        result[2] += (z + lift - result[2]) * seal;
    }
    result
}

/// Both margins end in one folded strip. In a pucker its two sides
/// can sit only hundredths of a millimetre apart. Even a small difference
/// in how their separate triangles get smoothed can pull one through
/// the other. Give the turn one translation in fitted space. The cheek
/// behind it stays at the teeth and the two lips are free in front.
pub(crate) fn gather_corners(channel: super::Channel, rest: &[Point], shift: &mut [Point]) {
    if !gathers(channel.kind()) {
        return;
    }
    debug_assert_eq!(rest.len(), shift.len());
    let mut motion = [[0.; 3]; 2];
    let mut count = [0_u32; 2];
    for (&[x, y, z], &by) in rest.iter().zip(shift.iter()) {
        if (x.abs() - CORNER).abs() < 0.95 && y < -82. && (z - seam(x)).abs() < 2. {
            let i = usize::from(x < 0.);
            motion[i] = crate::math::add(motion[i], by);
            count[i] += 1;
        }
    }
    for i in 0..2 {
        if count[i] > 0 {
            motion[i] = mul(motion[i], 1. / f64::from(count[i]));
        }
    }
    for (&[x, y, z], by) in rest.iter().zip(shift) {
        let i = usize::from(x < 0.);
        let r = x.abs();
        if count[i] == 0 || y >= -73. || !(19. ..30.).contains(&r) || !(1607. ..1631.).contains(&z)
        {
            continue;
        }
        // The lower corner turns back into the cheek. Carry its outer
        // edge with the roll so a raised chin cannot buckle the strip
        // while pursing. Ease out above the seal and beside the teeth.
        let below = smooth(r, 21., 24.) * smooth(seam(x) - z, 1., 5.);
        let end = smooth(r, 19., 22.)
            * smooth(r, 30., 25.)
            * smooth(y, -73., -78.8 + 1.9 * below)
            * smooth((z - seam(x)).abs(), 10.5, 4.6);
        *by = crate::math::mix(*by, motion[i], end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_premolar_holds_the_lining_but_not_the_outer_cheek() {
        for sign in [-1., 1.] {
            let cheek = [sign * 35.5, -78.55, 1618.49];
            let wall = [sign * 22., -74., 1618.];
            assert_eq!(premolar_lining(cheek, -0.37), 0.);
            assert_eq!(premolar_lining(wall, 3.), 0.);
            assert_eq!(premolar_lining(wall, 3.75), 0.5);
            assert_eq!(premolar_lining(wall, 6.), 1.);
            assert_eq!(premolar_lining([sign * 10., -74., 1618.], 6.), 0.);
        }
    }

    #[test]
    fn gathers_share_each_fold_motion_and_leave_the_deep_cheek_alone() {
        let at = |x, y, d| [x, y, seam(x) + d];
        let rest = [
            at(CORNER, -86., 0.1),
            at(CORNER, -86., -0.1),
            at(-CORNER, -86., 0.),
            at(-CORNER, -80., 0.),
            at(CORNER, -72., 0.),
            at(0., -86., 0.),
        ];
        let original = [
            [2., -4., 1.],
            [4., -2., -1.],
            [-2., -1., 3.],
            [0.; 3],
            [0.; 3],
            [0.; 3],
        ];
        let mut seen = [false; 2];
        for channel in crate::expression::channels() {
            let mut shift = original;
            gather_corners(channel, &rest, &mut shift);
            if matches!(channel.kind(), Kind::Pucker | Kind::Funnel) {
                seen[usize::from(channel.kind() == Kind::Funnel)] = true;
                assert_eq!(shift[0], [3., -3., 0.]);
                assert_eq!(shift[1], shift[0]);
                assert_eq!(shift[2], original[2]);
                assert_eq!(shift[3], original[2]);
                assert_eq!(shift[4..], original[4..]);
                // A part without a crease on this side has no motion to borrow.
                let mut alone = [[1.; 3]];
                gather_corners(channel, &rest[3..4], &mut alone);
                assert_eq!(alone, [[1.; 3]]);
            } else {
                assert_eq!(shift, original);
            }
        }
        assert_eq!(seen, [true; 2]);
    }

    #[test]
    fn deep_lower_fold_stays_with_the_jaw_while_the_lip_can_slide() {
        assert_eq!(free_lining([3., -84.9, 1604.5], 1.), 1.);
        for x in [-14., -9., 9., 14.] {
            assert_eq!(free_lining([x, -74., 1606.], 1.), 0.);
            assert_eq!(free_lining([x, -88., 1612.], 1.), 1.);
            assert_eq!(free_lining([x, -74., 1627.], 0.), 1.);
        }
    }

    #[test]
    fn pucker_lines_are_shallow_uneven_and_end_above_the_chin() {
        let row = |d: f64| -> Vec<f64> {
            let x = (-80..=80).map(|i| 0.25 * f64::from(i));
            x.map(|x| pucker_lines(x, d)).collect()
        };
        for d in [-5., 5., 8.] {
            let line = row(d);
            let mean = line.iter().sum::<f64>() / line.len() as f64;
            assert!(mean.abs() < 0.01, "{d}: {mean}");
            let most = line.iter().fold(0f64, |m, v| m.max(v.abs()));
            assert!((0.03..0.15).contains(&most), "{d}: {most}");
            // The left half is not the mirror image of the right.
            let mirrored = line.iter().zip(line.iter().rev());
            let differs = mirrored.map(|(a, b)| (a - b).abs()).fold(0., f64::max);
            assert!(differs > 0.02, "{d}: {differs}");
        }
        for d in [-8., -12., 0., 16.] {
            assert!(row(d).iter().all(|&v| v == 0.), "{d}");
        }
    }
}
