//! Scalp hair, brows and lashes, grown strand by strand from the fitted skin.
//! Every strand is a narrow opaque ribbon, so no viewer has to sort transparency.
//! Regions are written in rest millimetres and strands follow the fitted head.
use super::{
    express::{Acting, Bend, LidRoot, Shapes, Strand},
    mesh::fitted,
    micro::{bell, noise},
    pack::Part,
    pigment::{brow_lift, brow_line, brow_rise, linear},
    sway::{Chain, Sway},
};
use crate::{
    Body, Hair, JOINTS, Point, Sex, Tone,
    basis::Region,
    gltf::{Buffer, y_up},
    math::{add, cross, dist, dot, length, mix, mul, normals, sub, unit},
    shape::smooth,
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    f64::consts::{PI, TAU},
};

mod bob;
mod lids;
mod pinna;
mod tail;

/// Head centre of the rest section.
const CENTRE: Point = [0., 10., 1712.];
/// Where the hair spirals out on the crown.
const WHORL: Point = [8., 66., 1788.];
const DOWN: Point = [0., 0., -1.];
/// Side of a parting, as rest millimetres to the left of the midline.
const PART: f64 = 20.;
/// Loose hair starts to swing this far below the centre of the head, in rest millimetres.
const HINGE: f64 = 30.;
/// Lowest level that a bob reaches below the centre of the head, in rest millimetres.
const BOB: f64 = 122.;
/// Directions around the head in which a bob swings by itself.
const SECTORS: usize = 12;
const NAPE_FLOOR_MM: f64 = 1585.;
/// At the neck, spread the transition of the dense short cut farther up the scalp.
const CROP_FADE_EXTRA_MM: f64 = 8.;

/// Lower edge of the scalp hair, as azimuth from the front in degrees and height.
const HAIRLINE: [(f64, f64); 17] = [
    (0., 1757.),
    (22., 1758.),
    (36., 1753.),
    (46., 1742.),
    (52., 1724.),
    (57., 1706.),
    (63., 1692.),
    (68., 1672.),
    (72., 1660.),
    (77., 1664.),
    (81., 1684.),
    (86., 1698.),
    (100., 1701.),
    (108., 1690.),
    (116., 1656.),
    (134., 1611.),
    (180., 1597.),
];

fn table(rows: &[(f64, f64)], x: f64) -> f64 {
    let i = rows.partition_point(|r| r.0 <= x).clamp(1, rows.len() - 1);
    let (a, b) = (rows[i - 1], rows[i]);
    a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0)).clamp(0., 1.)
}

/// Azimuth about the head axis in degrees. Zero is the front and 180 is the back.
fn around([x, y, _]: Point) -> f64 {
    x.abs().atan2(CENTRE[1] - y).to_degrees()
}

/// Centre of the lock a root belongs to, in rest millimetres. Locks are the cells around
/// jittered points of a grid, so neighbouring hairs share one and no pattern repeats.
fn lock_centre(p: Point, cell: f64, seed: u64) -> Point {
    let home = p.map(|x| (x / cell).floor() as i64);
    let mut best = (f64::INFINITY, p);
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let c = [home[0] + dx, home[1] + dy, home[2] + dz];
                let key = (c[0] as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ (c[1] as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
                    ^ (c[2] as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
                let mut dice = Dice::new(seed ^ key);
                let q = c.map(|i| (i as f64 + dice.next()) * cell);
                let d = dist(p, q);
                if d < best.0 {
                    best = (d, q);
                }
            }
        }
    }
    best.1
}

fn lock_dice(centre: Point, seed: u64) -> Dice {
    Dice::new(
        centre
            .map(f64::to_bits)
            .into_iter()
            .fold(seed, |a, b| a ^ b.rotate_left(17)),
    )
}

/// A repeatable stream of values in 0..1.
struct Dice(u64);
impl Dice {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5DEE_CE66)
    }
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }
    /// Uniform in -1..1.
    fn swing(&mut self) -> f64 {
        2. * self.next() - 1.
    }
    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
}

/// What this person's hair looks like.
pub(super) struct Growth {
    pub(super) style: Hair,
    pub(super) colour: Point,
    pub(super) grey: f64,
    brow_grey: f64,
    lash_grey: f64,
    // Keep the tiny follicle groups with this face across changes of
    // age, hairstyle, pigmentation, lighting and expression.
    follicles: u64,
    recession: f64,
    /// How far sideburns have grown.
    burns: f64,
    arch: f64,
    rise: f64,
    child: f64,
}

impl Growth {
    pub(super) fn new(b: &Body) -> Self {
        let r = &b.person().request;
        let look = b.appearance();
        let male = r.sex == Sex::Male;
        let follicles = (u64::from(r.face) << 32) ^ (u64::from(male) << 31);
        let (brow_grey, lash_grey) = orbital_grey(r.age_years, follicles);
        let style = match look.hair {
            Hair::Auto if male => Hair::Crop,
            Hair::Auto => Hair::Bob,
            chosen => chosen,
        };
        let child = 1. - smooth(r.age_years, 6., 17.);
        let shade = match look.tone {
            Tone::Light => [122., 90., 60.],
            Tone::Warm => [66., 44., 31.],
            Tone::Brown => [38., 27., 22.],
            Tone::Deep => [25., 20., 18.],
        };
        Self {
            style,
            colour: linear(mul(shade, 1. + 0.16 * child)),
            grey: smooth(r.age_years, 36., 82.),
            brow_grey,
            lash_grey,
            follicles,
            arch: brow_lift(b),
            rise: brow_rise(b),
            recession: if male {
                smooth(r.age_years, 22., 75.)
            } else {
                0.
            },
            burns: if male {
                smooth(r.age_years, 15., 21.)
            } else {
                0.
            },
            child,
        }
    }

    /// Share of full root density at a point of the rest head, 0 to 1.
    pub(super) fn cover(&self, p: Point) -> f64 {
        let nape = smooth(around(p), 106., 136.);
        let (height, rise) = if self.style == Hair::Crop {
            (self.crop_height(p), 9. + CROP_FADE_EXTRA_MM)
        } else {
            (self.inside(p), 9.)
        };
        smooth(height, -1. - 4. * nape, 8. + rise * nape)
    }

    /// The same for hair cut short, which thins out over a wider band.
    fn faded(&self, p: Point) -> f64 {
        let nape = smooth(around(p), 106., 136.);
        smooth(self.crop_height(p), -5., 17. + CROP_FADE_EXTRA_MM * nape)
    }

    /// Short curls per rest square millimetre between the long spirals.
    /// At the nape the first rise in density (long plus fine) ends at
    /// 7 mm. Continue from there without a step. Leave the forehead open.
    fn short_coils(&self, p: Point) -> f64 {
        0.072 * smooth(self.inside(p), 7., 23.) * smooth(around(p), 65., 96.)
    }

    /// Fine roots per rest square millimetre. At the nape, fill the
    /// difference between two fades. Adding the full forehead fringe here
    /// made a narrow ridge of roots in front of the longer hair.
    fn fringe_density(&self, p: Point) -> f64 {
        let d = self.inside(p);
        let temples = 0.55 * smooth(d, -7., 1.) * smooth(d, 11., 2.);
        // The least dense cut has 0.17 long strands per square millimetre.
        // The fine roots start 7 mm before the long ones. Where the
        // hairline wanders down, fade the very first roots to zero at
        // the neck. Six mm covers the 3.6 + 1.8 mm of variation below.
        let neck = smooth(p[2], NAPE_FLOOR_MM, NAPE_FLOOR_MM + 6.);
        let rear = 0.17 * neck * (smooth(d, -12., 7.) - smooth(d, -5., 17.));
        mix_1(temples, rear, smooth(around(p), 106., 136.))
    }

    /// Height of a point above the hairline, in rest millimetres.
    fn inside(&self, p: Point) -> f64 {
        if self.style == Hair::None || p[2] < NAPE_FLOOR_MM {
            return -100.;
        }
        let wander = 3.6 * noise(p[0] / 5.2, (p[2] + p[1]) / 6.1, 2048)
            + 1.8 * noise(p[0] * 0.6, p[1] * 0.4, 577);
        p[2] - (self.margin_height(around(p)) + wander)
    }

    fn margin_height(&self, az: f64) -> f64 {
        // The temples recede first. Sideburns are a grown man's.
        let temple = 13. * self.recession * bell(az, 36., 15.) + 5. * self.recession;
        let burn = (1. - self.burns) * 26. * bell(az, 72., 7.);
        table(&HAIRLINE, az) + temple + burn
    }

    /// The short hairs under a pulled lock tend to lie with it.
    /// Leave more of them loose at the very edge. Keep the draws for
    /// their size, colour and lean independent of this decision.
    fn brushed_back(&self, p: Point, dice: &Dice) -> bool {
        if self.style != Hair::Ponytail {
            return false;
        }
        let front = smooth(around(p), 53., 30.);
        let loose = 0.25 * smooth(self.inside(p), 6., -5.);
        Dice::new(dice.0 ^ 0xF102).next() < 0.95 * front * (1. - loose)
    }

    /// At a steep temple a root well above the local hairline can still
    /// lie close to bare skin. Unroll a short arc on each side of this
    /// root and project onto those two segments. Keep the irregularity
    /// at the root, but use the smooth margin to estimate the slopes.
    /// Return the distance in rest mm and how much of the side fade applies.
    fn sloping_edge(&self, p: Point, height: f64) -> (f64, f64) {
        const SPAN_DEG: f64 = 6.;
        let run = p[0].hypot(p[1] - CENTRE[1]) * SPAN_DEG.to_radians();
        let az = around(p);
        // The nape already has a separate, wider fade. Return to it
        // over the same arc as the change in follicle density.
        let side = smooth(az, 136., 106.);
        if side == 0. || run == 0. {
            return (height, 0.);
        }
        let here = self.margin_height(az);
        let mut nearest = height;
        for angle in [az - SPAN_DEG, az + SPAN_DEG] {
            let rise = self.margin_height(angle.clamp(0., 180.)) - here;
            let along = (rise * height / (rise * rise + run * run)).clamp(0., 1.);
            nearest = nearest.min((run * along).hypot(height - rise * along));
        }
        (mix_1(height, nearest, side), side)
    }

    /// Measure the crop across the temple. A purely vertical fade
    /// narrows to a sharp line here. Keep more hair in the narrow
    /// sideburn and ease the transition behind the ear.
    fn crop_height(&self, p: Point) -> f64 {
        let height = self.inside(p);
        let az = around(p);
        if height <= 0. || az <= 36. || az >= 136. {
            return height;
        }
        let (margin, _) = self.sloping_edge(p, height);
        let strength = 0.5 + 0.5 * smooth(az, 70., 55.) + 0.25 * smooth(az, 80., 107.);
        mix_1(height, margin, strength * smooth(az, 36., 52.))
    }

    fn pulled_edge(&self, p: Point) -> (f64, f64) {
        let (margin, side) = self.sloping_edge(p, self.inside(p).max(0.));
        let width = 1. - 0.32 * side * smooth(margin, 14., 3.);
        (margin, width)
    }

    /// The roots at the nape and forehead can cross in the first
    /// few rows. Keep the comb steady beside the ears and in the
    /// interior, where the hair is already gathered.
    fn pulled_bend(&self, p: Point) -> f64 {
        let az = around(p);
        let edge = smooth(az, 46., 25.) + smooth(az, 106., 136.);
        edge * smooth(self.inside(p), 23., 7.)
    }

    /// Tight coils scatter light, while straight locks keep a soft streak.
    pub(super) fn roughness(&self) -> f64 {
        if self.style == Hair::Coils {
            0.62
        } else {
            0.44
        }
    }

    /// A high root at the temple can be only a few millimetres from
    /// bare skin. Fade the tint across that distance independently of
    /// how many strands grow there and how thick each one is.
    fn root_shadow(&self, p: Point) -> f64 {
        let cover = self.cover(p);
        if cover == 0. || !matches!(self.style, Hair::Crop | Hair::Ponytail) {
            return cover;
        }
        let az = around(p);
        let temple = smooth(az, 28., 44.) * smooth(az, 99., 74.);
        if temple == 0. {
            return cover;
        }
        let (margin, _) = self.sloping_edge(p, self.inside(p).max(0.));
        cover * mix_1(1., smooth(margin, 0., 11.), temple)
    }

    /// Hair and its shadow tint the skin between the strands.
    pub(super) fn tint(&self, skin: Point, p: Point) -> Point {
        let under = mix(mul(skin, 0.42), self.colour, 0.6);
        mix(skin, under, 0.9 * self.root_shadow(p))
    }

    /// Colour of one drawn strand of a width in millimetres. Greying turns whole hairs. A strand
    /// on the scalp stands for about ten of them side by side, so it holds some of each kind.
    fn strand(&self, dice: &mut Dice, width: f64) -> Point {
        self.pigment(dice, width, self.grey)
    }

    fn pigment(&self, dice: &mut Dice, width: f64, grey: f64) -> Point {
        let hairs = (width / HAIR_MM).round().max(1.) as i32;
        let share = f64::from(count_of(hairs, grey, dice.next())) / f64::from(hairs);
        let warm = 1. + 0.10 * dice.swing();
        let light = dice.between(0.72, 1.32);
        let own = [
            self.colour[0] * light * warm,
            self.colour[1] * light,
            self.colour[2] * light / warm,
        ];
        mix(
            own,
            linear(mul([178., 174., 167.], 0.9 + 0.1 * light)),
            share,
        )
    }
}

/// Chances per shaft, shared by the two sides. Many older people
/// retain dark brows and even more keep dark lashes (PMID 24448310,
/// Tables 4 and 5). These ramps are artistic choices, not an age
/// estimator. A fixed rank keeps each face on its own path.
fn orbital_grey(years: f64, follicles: u64) -> (f64, f64) {
    let brow = 0.49 * smooth(years, 30., 86.) - Dice::new(follicles ^ 0xB802).next();
    let lash = 0.18 * smooth(years, 48., 86.) - Dice::new(follicles ^ 0x1A52).next();
    let scattered = 0.018 * smooth(brow, 0., 0.22);
    let silver = 0.88 * smooth(brow, 0.20, 0.36).powi(2);
    (scattered + silver, 0.022 * smooth(lash, 0., 0.114))
}

/// Usual thickness of a hair on the head.
const HAIR_MM: f64 = 0.075;

/// How many of `n` hairs are grey if each is with chance `p`, for a number `u` from 0 to 1.
fn count_of(n: i32, p: f64, u: f64) -> i32 {
    if p >= 1. {
        return n;
    }
    let mut chance = (1. - p).powi(n);
    let mut below = chance;
    let mut k = 0;
    while u > below && k < n {
        chance *= f64::from(n - k) / f64::from(k + 1) * p / (1. - p);
        below += chance;
        k += 1;
    }
    k
}

/// Outer surface of the head as a radius over azimuth and height. Above the centre the
/// radius is spherical, and below it the radius is cylindrical. Both agree at the centre.
pub(super) struct Shell {
    centre: Point,
    scale: f64,
    radius: Vec<f64>,
}

const TURNS: usize = 120;
const RINGS: usize = 84;
/// Table rows above the centre. Each spans an equal angle.
const CAP: usize = 24;
/// Height of one row below the centre, in rest millimetres.
const RING_MM: f64 = 4.;

impl Shell {
    fn new(centre: Point, scale: f64, skin: &[Point]) -> Self {
        let mut s = Self {
            centre,
            scale,
            radius: vec![0.; TURNS * RINGS],
        };
        for p in skin {
            let (turn, ring, r) = s.locate(*p);
            let i = (turn.round() as usize) % TURNS;
            let k = (ring.round() as usize).min(RINGS - 1);
            let cell = &mut s.radius[k * TURNS + i];
            *cell = cell.max(r);
        }
        // Fill the cells that no vertex fell into from their neighbours.
        for _ in 0..6 {
            let old = s.radius.clone();
            for k in 0..RINGS {
                for i in 0..TURNS {
                    if old[k * TURNS + i] > 0. {
                        continue;
                    }
                    let near = [
                        old[k * TURNS + (i + 1) % TURNS],
                        old[k * TURNS + (i + TURNS - 1) % TURNS],
                        old[(k + 1).min(RINGS - 1) * TURNS + i],
                        old[k.saturating_sub(1) * TURNS + i],
                    ];
                    s.radius[k * TURNS + i] = near.into_iter().fold(0., f64::max);
                }
            }
        }
        s
    }

    /// Fractional column, fractional row and radius.
    fn locate(&self, p: Point) -> (f64, f64, f64) {
        let d = sub(p, self.centre);
        let flat = d[0].hypot(d[1]);
        let turn = (d[0].atan2(-d[1]) / TAU).rem_euclid(1.) * TURNS as f64;
        if d[2] >= 0. {
            let up = d[2].atan2(flat) / (0.5 * PI);
            (turn, CAP as f64 * (1. - up), length(d))
        } else {
            (turn, CAP as f64 - d[2] / (RING_MM * self.scale), flat)
        }
    }

    fn at(&self, turn: f64, ring: f64) -> f64 {
        let (i, k) = (turn.floor(), ring.floor());
        let (a, b) = (turn - i, ring - k);
        let g = |di: usize, dk: usize| {
            let col = (i as usize + di) % TURNS;
            let row = (k as usize + dk).min(RINGS - 1);
            self.radius[row * TURNS + col]
        };
        (g(0, 0) * (1. - a) + g(1, 0) * a) * (1. - b) + (g(0, 1) * (1. - a) + g(1, 1) * a) * b
    }

    /// Direction away from the head.
    fn out(&self, p: Point) -> Point {
        let mut d = sub(p, self.centre);
        d[2] = d[2].max(0.);
        unit(d)
    }

    /// Height of a point above the skin, in fitted millimetres.
    fn gap(&self, p: Point) -> f64 {
        let (turn, ring, r) = self.locate(p);
        r - self.at(turn, ring)
    }

    /// Move a point outward until it clears the skin by `clear`.
    pub(super) fn lift(&self, p: Point, clear: f64) -> Point {
        let short = clear - self.gap(p);
        if short > 0. {
            add(p, mul(self.out(p), short))
        } else {
            p
        }
    }
}

/// A patch of skin as points with outward normals, so that strands can be kept off it.
/// The shell cannot hold a thin ear or a lid without growing hair over it.
struct Guard {
    cells: HashMap<[i64; 3], Vec<(Point, Point)>>,
    low: Point,
    high: Point,
}

/// Edge of a guard cell and the reach of a search, in fitted millimetres.
const GUARD_CELL: f64 = 4.;
const GUARD_REACH: f64 = 8.;

impl Guard {
    fn new(skin: impl Iterator<Item = (Point, Point)>) -> Self {
        let mut guard = Self {
            cells: HashMap::new(),
            low: [f64::INFINITY; 3],
            high: [f64::NEG_INFINITY; 3],
        };
        for (p, n) in skin {
            guard.cells.entry(Self::cell(p)).or_default().push((p, n));
            for i in 0..3 {
                guard.low[i] = guard.low[i].min(p[i]);
                guard.high[i] = guard.high[i].max(p[i]);
            }
        }
        guard
    }

    fn cell(p: Point) -> [i64; 3] {
        p.map(|x| (x / GUARD_CELL).floor() as i64)
    }

    /// Height over the nearest skin point in reach, along its normal, and that normal.
    fn over(&self, p: Point) -> Option<(f64, Point)> {
        if (0..3).any(|i| p[i] < self.low[i] - GUARD_REACH || p[i] > self.high[i] + GUARD_REACH) {
            return None;
        }
        let c = Self::cell(p);
        let reach = (GUARD_REACH / GUARD_CELL).ceil() as i64;
        let mut best = (GUARD_REACH * GUARD_REACH, None);
        for dx in -reach..=reach {
            for dy in -reach..=reach {
                for dz in -reach..=reach {
                    let key = [c[0] + dx, c[1] + dy, c[2] + dz];
                    for &(q, n) in self.cells.get(&key).into_iter().flatten() {
                        let d = sub(p, q);
                        if dot(d, d) < best.0 {
                            best = (dot(d, d), Some((dot(d, n), n)));
                        }
                    }
                }
            }
        }
        best.1
    }

    /// Move a point out until it stands `gap` off the skin.
    fn clear(&self, p: Point, gap: f64) -> Point {
        match self.over(p) {
            Some((h, n)) if h < gap => add(p, mul(n, gap - h)),
            _ => p,
        }
    }
}

fn mix_1(a: f64, b: f64, t: f64) -> f64 {
    a + t * (b - a)
}

struct Root {
    at: Point,
    rest: Point,
    normal: Point,
    bind: usize,
}

/// Ribbons collected into one primitive.
#[derive(Default)]
struct Ribbons {
    at: Vec<Point>,
    normal: Vec<Point>,
    colour: Vec<Point>,
    joints: Vec<u8>,
    weights: Vec<[f64; 4]>,
    /// How far each point hangs below its hinge in fitted millimetres, and how freely it
    /// swings there, from 0 to 1.
    loose: Vec<[f64; 2]>,
    faces: Vec<u32>,
    /// Strands of the brows. They come after the scalp and before the lashes.
    brows: usize,
    /// Brows and lashes, which follow the skin that a facial action moves.
    strands: Vec<Strand>,
}

/// How one ribbon is drawn along its length.
struct Look {
    width: f64,
    /// Share of the width left at the tip.
    taper: f64,
    root: Point,
    tip: Point,
    /// Turn of the ribbon about its own length where it hangs free, in radians. Ribbons
    /// that all faced out from the head would be seen edge on at the outline.
    twist: f64,
}

/// Fraction of the nominal width along the guide. The wider locks
/// of the bob and pulled hair start finer and narrow more slowly.
/// Both profiles reach the same tip without widening at the root.
#[derive(Clone, Copy)]
enum WidthProfile {
    Full,
    Fine,
}

impl WidthProfile {
    fn root(self) -> f64 {
        match self {
            Self::Full => 1.,
            Self::Fine => 0.5,
        }
    }

    fn fraction(self, s: f64, tip: f64) -> f64 {
        let root = self.root();
        let change = (root - tip) * s * s;
        match self {
            Self::Full => root - change,
            Self::Fine => root - change * (0.2 + 0.8 * s * s),
        }
    }
}

/// How a scalp hair is drawn.
#[derive(Clone, Copy)]
struct Lay {
    width: f64,
    profile: WidthProfile,
    /// Brightness at the root, where little light reaches.
    depth: f64,
    twist: f64,
    /// Brightness shared by the hairs of one lock.
    light: f64,
}

#[derive(Clone, Copy)]
enum CoilLayer {
    Outer,
    Short,
}

/// Set out every lock before deciding which strands lie on the outside.
struct BobGuide {
    path: Vec<Point>,
    step: f64,
    lay: Lay,
    wave: BobWave,
}

/// The lock has a slow bend and each of its hairs has a finer wave.
struct BobWave {
    stray: bool,
    phase: f64,
    period_mm: f64,
    detail: f64,
    amplitude_mm: f64,
}

/// Fraction of the distance along a pulled guide. Even at the hairline
/// the derivative stays between 1/5 and 19/15, so the rows remain ordered.
fn pulled_distance(s: f64, edge: f64) -> f64 {
    s * (1. - 0.8 * edge * (1. - s) * (1. - s))
}

impl BobWave {
    fn new(layer: f64, stray: bool, own: &mut Dice, dice: &mut Dice) -> Self {
        Self {
            stray,
            phase: TAU * own.next(),
            period_mm: own.between(27.2, 44.8),
            detail: TAU * dice.next(),
            amplitude_mm: if stray { 1.85 } else { 1. + 0.5 * layer },
        }
    }
}

impl Lay {
    fn flat(width: f64, depth: f64) -> Self {
        Self {
            width,
            profile: WidthProfile::Full,
            depth,
            twist: 0.,
            light: 1.,
        }
    }
}

/// Keep the edges of a ribbon in order. The outward direction from the
/// head becomes unreliable when a curl starts by pointing straight out.
/// Measure the turn both across the chord and on the two triangles that
/// will span it. Their shared diagonal depends on the width at each end.
fn follow_edges(
    run: Point,
    along: Point,
    previous: Point,
    side: Point,
    widths: [f64; 2],
) -> Option<Point> {
    const KEEP: f64 = 0.25;
    let project = |v, axis| unit(sub(v, mul(axis, dot(v, axis))));
    let chord = unit(run);
    let across = project(previous, chord);
    let [a, b] = widths;
    let agreement = |next| {
        let first = unit(cross(previous, sub(run, mul(next, b))));
        let last = unit(cross(next, sub(run, mul(previous, a))));
        dot(previous, next)
            .min(dot(across, project(next, chord)))
            .min(dot(first, last))
    };
    // A ribbon can show either face. Retain its full twist when at
    // least a quarter of each direction survives the turn.
    let toward = agreement(side);
    if toward >= KEEP {
        return None;
    }
    let back = mul(side, -1.);
    let away = agreement(back);
    if away >= KEEP {
        return Some(back);
    }
    // At a tight turn, carry the previous edge into the new section.
    // Bisect the directions that preserve the edge in space and as
    // viewed along this segment. Both lie in the new section.
    let guide = unit(add(project(previous, along), project(across, along)));
    // If the previous edge nearly follows the new tangent, no
    // direction in this section may keep both triangles facing alike.
    // Let the row lean back towards the previous edge just far enough
    // to recover the same margin. Keep the centre and width fixed.
    let mut trial = if length(guide) < 0.5 {
        if away > toward { back } else { side }
    } else {
        let (near, score) = if dot(side, guide) < 0. {
            (back, away)
        } else {
            (side, toward)
        };
        unit(mix(guide, near, score.max(0.) / KEEP))
    };
    if agreement(trial) >= KEEP || agreement(previous) < KEEP {
        return Some(trial);
    }
    // Parallel edges are a known good end of the search unless the
    // previous edge and chord are collinear. Each step halves the arc.
    let mut held = previous;
    for _ in 0..6 {
        let mid = unit(add(held, trial));
        if agreement(mid) >= KEEP {
            held = mid;
        } else {
            trial = mid;
        }
    }
    Some(held)
}

impl Ribbons {
    /// `facing` gives the direction that each row turns its flat side to.
    fn push(
        &mut self,
        path: &[Point],
        facing: impl Fn(usize, Point) -> Point,
        look: &Look,
        bind: (&[u8], [f64; 4]),
    ) {
        self.push_spaced(path, None, WidthProfile::Full, facing, look, bind);
    }

    fn push_spaced(
        &mut self,
        path: &[Point],
        positions: Option<&[f64]>,
        profile: WidthProfile,
        facing: impl Fn(usize, Point) -> Point,
        look: &Look,
        bind: (&[u8], [f64; 4]),
    ) {
        let n = path.len();
        if n < 2 {
            return;
        }
        let first = self.at.len() as u32;
        let mut previous = None;
        for (k, &p) in path.iter().enumerate() {
            let s = match positions {
                Some(u) => u[k] / u[n - 1],
                None => k as f64 / (n - 1) as f64,
            };
            let along = unit(sub(path[(k + 1).min(n - 1)], path[k.saturating_sub(1)]));
            let mut out = facing(k, p);
            out = unit(sub(out, mul(along, dot(out, along))));
            if length(out) < 0.5 {
                let axis = if along[0].abs() < 0.5 {
                    [1., 0., 0.]
                } else {
                    [0., 1., 0.]
                };
                out = unit(cross(along, axis));
            }
            let side = unit(cross(along, out));
            let (sin, cos) = (look.twist * smooth(s, 0.2, 0.55)).sin_cos();
            let (mut out, mut side) = (
                add(mul(out, cos), mul(side, sin)),
                sub(mul(side, cos), mul(out, sin)),
            );
            let half = 0.5 * look.width * profile.fraction(s, look.taper);
            if let Some((prior, edge, width)) = previous
                && let Some(next) = follow_edges(sub(p, prior), along, edge, side, [width, half])
            {
                side = next;
                out = unit(cross(side, along));
            }
            previous = Some((p, side, half));
            for sign in [-1., 1.] {
                self.at.push(add(p, mul(side, sign * half)));
                // Tilt the edges apart so that a flat ribbon shades like a round lock.
                self.normal.push(unit(add(out, mul(side, sign * 0.75))));
                self.colour.push(mix(look.root, look.tip, s));
                self.joints.extend_from_slice(bind.0);
                self.weights.push(bind.1);
            }
            if k > 0 {
                let i = first + 2 * k as u32;
                self.faces.extend([i - 2, i - 1, i, i, i - 1, i + 1]);
            }
        }
        self.loose.resize(self.at.len(), [0.; 2]);
    }

    /// Take the ribbons from point `first` on. The scalp hair comes before the brows and lashes.
    fn split_off(&mut self, first: usize) -> Self {
        let cut = self.faces.partition_point(|&i| (i as usize) < first);
        let faces = self.faces.split_off(cut);
        Self {
            at: self.at.split_off(first),
            normal: self.normal.split_off(first),
            colour: self.colour.split_off(first),
            joints: self.joints.split_off(4 * first),
            weights: self.weights.split_off(first),
            loose: self.loose.split_off(first),
            faces: faces.iter().map(|i| i - first as u32).collect(),
            brows: std::mem::take(&mut self.brows),
            strands: std::mem::take(&mut self.strands),
        }
    }

    /// Record that everything since `first` grows from one place on the resting skin.
    fn rooted(&mut self, first: usize, rest: Point, root: Point, lid: Option<LidRoot>) {
        let points = [first, self.at.len()];
        self.strands.push(Strand {
            lid,
            points,
            rest,
            root,
        });
    }

    /// The first share stays on the head or the strand's original skin.
    /// All following shares belong to the moving links. Use the same
    /// four influences across the row, including when two links tie
    /// for the last slot.
    fn carry_row(&mut self, first: usize, style: Hair, mut held: Vec<(u8, f64)>) {
        if held.len() <= 1 {
            return;
        }
        if style == Hair::Bob {
            // The nape can follow the neck as well as the head. Keep
            // that split as the lock starts to leave the skin.
            let fixed = held.remove(0).1;
            for (&joint, weight) in self.joints[4 * first..].iter().zip(self.weights[first]) {
                let share = fixed * weight;
                if share > 0. {
                    held.push((joint, share));
                }
            }
        }
        held.sort_by(|a, b| b.1.total_cmp(&a.1));
        held.resize(4, (0, 0.));
        let total: f64 = held.iter().map(|h| h.1).sum();
        for (k, (joint, weight)) in held.into_iter().enumerate() {
            for i in [first, first + 1] {
                self.joints[4 * i + k] = joint;
                self.weights[i][k] = weight / total;
            }
        }
    }

    /// Record how the last strand hangs, row by row.
    fn hang(&mut self, rows: usize, row: impl Fn(usize, Point) -> [f64; 2]) {
        let first = self.at.len() - 2 * rows;
        for i in first..self.at.len() {
            self.loose[i] = row((i - first) / 2, self.at[i]);
        }
    }
}

struct Groomer<'a> {
    growth: &'a Growth,
    shell: Shell,
    under: Option<Shell>,
    ears: Guard,
    pinnae: pinna::Pinnae,
    lids: lids::Lids,
    face: &'a Part,
    scale: f64,
    whorl: Point,
    out: Ribbons,
}

/// Let neighbouring strands cross on their way off the skin.
/// Measure from each root so the turn ends before the hair gathers
/// at the band, regardless of the spacing of the guide rows.
fn bend_pulled(path: &mut [Point], shell: &Shell, strength: f64, phase: f64) {
    if strength == 0. {
        return;
    }
    let [root, inner @ .., _] = path else { return };
    for p in inner {
        let offset = sub(*p, *root);
        let mm = length(offset) / shell.scale;
        let amount = strength * smooth(mm, 0., 7.) * smooth(mm, 32., 12.);
        if amount == 0. {
            continue;
        }
        let across = unit(cross(shell.out(*p), offset));
        let shift = -1.4 * shell.scale * amount * (phase + TAU * mm / 60.).cos();
        *p = shell.lift(add(*p, mul(across, shift)), 0.5 * shell.scale);
    }
}

/// The high wisps can dip back towards the comb along the crown.
/// Use distance along the unaltered strand, including its curves.
/// Leave both the first bend and the approach to the band alone.
fn settle_flyaway(path: &mut [Point], shell: &Shell, phase: f64, dice: &Dice) {
    let Some(mut last) = path.first().copied() else {
        return;
    };
    let run = path.windows(2).map(|w| dist(w[0], w[1])).sum::<f64>() / shell.scale;
    let pitch = 32. * Dice::new(dice.0 ^ 0xAF61).between(0.85, 1.15);
    let mut mm = 0.;
    for p in path {
        mm += dist(last, *p) / shell.scale;
        last = *p;
        let up = (p[2] - shell.centre[2]) / shell.scale;
        let fade = smooth(up, 28., 68.) * smooth(mm, 24., 40.) * smooth(run - mm, 24., 40.);
        if fade == 0. {
            continue;
        }
        let excess = (shell.gap(*p) / shell.scale - 3.).clamp(0., 2.4);
        let wave = 0.5 + 0.5 * (phase + TAU * mm / pitch).cos();
        let dip = shell.scale * fade * excess * (0.08 + 0.7 * wave);
        *p = sub(*p, mul(shell.out(*p), dip));
    }
}

/// Leave room for the neck to turn under the short hairs at the
/// back of a bob. Ease out the inner layer without cutting a shelf
/// across it. The outer locks keep their own fall.
fn ease_nape(shell: &Shell, points: &mut [Point], positions: &[f64], step: f64) {
    let root = mul(sub(points[0], shell.centre), 1. / shell.scale);
    let nape = smooth(root[1], 12., 44.) * smooth(-root[2], 68., 100.);
    if nape == 0. {
        return;
    }
    let mut lifts: Vec<_> = points
        .iter()
        .zip(positions)
        .map(|(&p, &u)| {
            let mm = u * step / shell.scale;
            let bow = smooth(mm, 0., 20.) * smooth(mm, 45., 24.);
            let inner = smooth(shell.gap(p) / shell.scale, 6., 1.);
            2. * shell.scale * nape * bow * inner
        })
        .collect();
    // A wave can double back. Two rows far apart on the guide then
    // sit close together. Limit the change in lift in both directions
    // by the distance actually left between them. The steepest part
    // of the 2 mm rise over 20 mm has slope 1.5 * 2 / 20.
    let limit = |i: usize| 0.15 * dist(points[i], points[i + 1]);
    for i in 1..lifts.len() {
        lifts[i] = lifts[i].min(lifts[i - 1] + limit(i - 1));
    }
    for i in (1..lifts.len()).rev() {
        lifts[i - 1] = lifts[i - 1].min(lifts[i] + limit(i - 1));
    }
    for (p, lift) in points.iter_mut().zip(lifts).skip(1) {
        *p = add(*p, mul(shell.out(*p), lift));
    }
}

/// Part the crop to the left of the midline. Ease the comb back into
/// the growth from the whorl as it crosses the shorter temple. Otherwise
/// the whole lock catches the same highlight down to the sideburn.
fn crop_sweep([x, y, z]: Point, part_noise: f64) -> Point {
    let across = x - 6. * part_noise;
    let part = smooth(across, 25., 42.);
    let front = smooth(y, 9., -63.) * smooth(z, 1713., 1769.);
    let weight = front * (1. - smooth(across, 3., 48.));
    [
        (2. * part - 1.) * 1.29 * weight,
        0.48 * weight,
        0.44 * weight,
    ]
}

/// The long hairs diverge above the part. Behind the ears, even
/// the clipped hairs can stand or lean at the tip. Leave stubble
/// alone and let the shorter turn die away towards the crown.
fn crop_turn(p: Point, long: f64) -> f64 {
    let crown = smooth(p[2], 1740., 1792.) * smooth(long, 14., 27.);
    let rear = smooth(around(p), 106., 136.) * smooth(p[2], 1770., 1710.) * smooth(long, 3., 8.);
    mix_1(crown, 1., rear)
}

/// Follow the comb through the first step, then rotate each original
/// step, keeping its length before lifting it off the scalp.
fn turn_crop(path: &mut [Point], shell: &Shell, root: Point, long: f64, dice: &Dice) {
    let strength = crop_turn(root, long);
    if strength == 0. {
        return;
    }
    // Leave the stream used for the colour of this strand untouched.
    let mut curl = Dice::new(dice.0 ^ 0xC401);
    let amount = 0.29 * strength * curl.between(0.75, 1.25);
    let phase = TAU * curl.next();
    let rate = 1.83 * curl.between(0.88, 1.12);
    let turn = if curl.next() < 0.5 { -rate } else { rate };
    let top = smooth(root[2], 1694., 1782.);
    let mut prior = path[1];
    for i in 2..path.len() {
        let s = i as f64 / (path.len() - 1) as f64;
        let step = sub(path[i], prior);
        prior = path[i];
        let axis = unit(step);
        let side = unit(cross(shell.out(prior), axis));
        let up = unit(cross(axis, side));
        let (sin, cos) = (phase + turn * (i - 1) as f64).sin_cos();
        let offset = add(mul(side, sin), mul(up, cos));
        let direction = unit(add(axis, mul(offset, amount * smooth(s, 0.25, 0.85))));
        let point = add(path[i - 1], mul(direction, length(step)));
        path[i] = shell.lift(point, (0.5 + 2.4 * s * top) * shell.scale);
    }
}

impl Groomer<'_> {
    /// Roots spread over the skin with a density per rest square millimetre.
    fn roots(
        &self,
        skin: &[Point],
        normals: &[Point],
        seed: u64,
        density: impl Fn(Point) -> f64,
    ) -> Vec<(Root, Dice)> {
        let mut roots = Vec::new();
        // The triangles of the ears come after those of the skull.
        let skull = self.face.sections[0].triangles;
        for (t, f) in self.face.faces[..skull].iter().enumerate() {
            let [a, b, c] = f.map(|i| i as usize);
            let rest = [a, b, c].map(|i| self.face.rest_mm[i]);
            let middle = mul(add(add(rest[0], rest[1]), rest[2]), 1. / 3.);
            let wanted = density(middle);
            if wanted <= 0. {
                continue;
            }
            let area = 0.5 * length(cross(sub(rest[1], rest[0]), sub(rest[2], rest[0])));
            let mut dice = Dice::new(seed ^ (t as u64) << 8);
            let count = (wanted * area + dice.next()) as usize;
            for k in 0..count {
                let mut dice = Dice::new(seed ^ (t as u64) << 8 ^ (k as u64 + 1));
                let (mut u, mut v) = (dice.next(), dice.next());
                if u + v > 1. {
                    (u, v) = (1. - u, 1. - v);
                }
                let blend =
                    |p: [Point; 3]| add(mul(p[0], 1. - u - v), add(mul(p[1], u), mul(p[2], v)));
                roots.push((
                    Root {
                        at: blend([skin[a], skin[b], skin[c]]),
                        rest: blend(rest),
                        normal: unit(blend([normals[a], normals[b], normals[c]])),
                        bind: a,
                    },
                    dice,
                ));
            }
        }
        roots
    }

    fn bind(&self, i: usize) -> (&[u8], [f64; 4]) {
        (&self.face.joints[i * 4..i * 4 + 4], self.face.weights[i])
    }

    /// Direction along the skin away from the whorl.
    fn flow(&self, r: &Root) -> Point {
        let away = sub(r.at, self.whorl);
        unit(sub(away, mul(r.normal, dot(away, r.normal))))
    }

    fn emit(
        &mut self,
        r: &Root,
        path: &mut [Point],
        dice: &mut Dice,
        mut lay: Lay,
        positions: Option<&[f64]>,
    ) {
        // Only hairs that grow out of the skin get finer at the hairline.
        lay.width *= 0.33 + 0.67 * self.growth.cover(r.rest);
        for p in &mut path[1..] {
            *p = self.ears.clear(*p, 0.5 * self.scale);
        }
        let scalp = self.under.as_ref().unwrap_or(&self.shell);
        // A pulled strand that cannot reach the band can fall loose at
        // the temple. Give it its own stream without moving the colour
        // draws or changing the small hairs under it.
        let pulled =
            self.growth.style == Hair::Ponytail && matches!(lay.profile, WidthProfile::Fine);
        let wisp = pulled.then(|| Dice::new(dice.0 ^ 0x5A17));
        self.pinnae
            .comb(path, r.normal, lay, wisp, scalp, &self.ears);
        let facing: Vec<Point> = path.iter().map(|&p| self.shell.out(p)).collect();
        self.emit_facing(r.bind, path, &facing, dice, lay, positions);
    }

    fn emit_facing(
        &mut self,
        bind_vertex: usize,
        path: &[Point],
        facing: &[Point],
        dice: &mut Dice,
        lay: Lay,
        positions: Option<&[f64]>,
    ) {
        let width = lay.width;
        let colour = mul(self.growth.strand(dice, width), lay.light);
        let look = Look {
            width: width * self.scale,
            taper: 0.11,
            // Light seldom reaches the roots.
            root: mul(colour, lay.depth),
            tip: mul(colour, 1.18),
            twist: lay.twist,
        };
        let bind = {
            let (j, w) = self.bind(bind_vertex);
            (j.to_vec(), w)
        };
        self.out.push_spaced(
            path,
            positions,
            lay.profile,
            |k, _| facing[k],
            &look,
            (&bind.0, bind.1),
        );
    }

    /// Short, fine hairs follow the skin beyond the last full locks. They
    /// have their own root distribution so changing the cut does not
    /// advance the random sequence of a neighbouring long strand.
    fn fringe(&mut self, r: &Root, dice: &mut Dice) {
        let brushed = self.growth.brushed_back(r.rest, dice);
        let bend = dice.swing();
        let lean = dice.swing();
        let (t, reach, spread, rise) = if brushed {
            let back = [0., 0.6, 1.];
            let along = unit(sub(back, mul(r.normal, dot(back, r.normal))));
            (along, dice.between(8., 18.), 0.6, 0.73)
        } else {
            (self.flow(r), dice.between(3.5, 14.), 1., 1.)
        };
        let across = cross(r.normal, t);
        let length = self.scale * reach;
        let arch = self.scale * dice.between(0.65, 2.6) * rise;
        // Even on a bob, the fine hairs under the long locks follow
        // the skull. Lifting them onto the pinna cuts through its rim.
        let scalp = self.under.as_ref().unwrap_or(&self.shell);
        let mut path = [add(r.at, mul(r.normal, -0.35)); 5];
        for k in 1..path.len() {
            let s = k as f64 * 0.25;
            let tangent = unit(add(
                t,
                mul(across, spread * (lean + 1.45 * (s - 0.5) * bend)),
            ));
            let p = add(path[k - 1], mul(tangent, length * 0.25));
            let lifted = scalp.lift(p, 0.4 * self.scale + arch * (PI * s).sin());
            // Carry the deflection into the next step. A hair tucked
            // between pinna and scalp can otherwise step across the rim
            // before the ribbon is laid down.
            path[k] = self.ears.clear(lifted, 0.5 * self.scale);
        }
        let lay = Lay::flat(dice.between(0.13, 0.25), 0.67);
        self.emit(r, &mut path, dice, lay, None);
    }

    /// Short hair that lies close at the sides and stands a little on top.
    fn crop(&mut self, r: &Root, dice: &mut Dice) {
        let [_, y, z] = r.rest;
        let top = smooth(z, 1694., 1782.);
        let front = smooth(y, 4., -66.) * top;
        // Barbers taper the sides and the nape. The hair over the forehead keeps its length.
        let faded = self.growth.faded(r.rest);
        let taper = mix_1(0.18 + 0.82 * faded, 1., top * faded);
        let lock = |k: f64| noise(r.rest[0] / 9. + 31. * k, (y - z) / 8., 2048);
        let body = 7.5 + 24. * top + 13. * front;
        let long = body * taper * (1. + 0.23 * lock(3.)) * dice.between(0.72, 1.08);
        let rows = if long < 11. { 4 } else { 5 };
        let step = long * self.scale / (rows - 1) as f64;
        // Neighbouring hairs share a direction and gather towards their tips.
        // Sweep over the brow from the shorter temple. Finer strands
        // follow the same turn without all ending on one horizontal line.
        let [side, back, up] = crop_sweep(r.rest, lock(4.));
        let sweep = add(
            self.flow(r),
            [
                side + 0.39 * lock(0.),
                0.36 * lock(1.) + back,
                0.34 * lock(2.) + up,
            ],
        );
        // Hairs at the whorl turn around it and stand up, so only a little scalp shows there.
        let crown = smooth(dist(r.at, self.whorl) / self.scale, 26., 3.);
        let swirl = cross(r.normal, self.flow(r));
        let stray = [dice.swing(), dice.swing(), 0.];
        let sweep = add(sweep, mul(add(mul(swirl, 0.9), mul(stray, 0.9)), crown));
        let comb = unit(sub(sweep, mul(r.normal, dot(sweep, r.normal))));
        let rise = 0.30 + 0.48 * top + 0.29 * front + 0.32 * crown + 0.21 * lock(5.);
        let mut v = unit(add(mul(r.normal, rise), comb));
        let mut p = add(r.at, mul(r.normal, -0.4));
        let mut path = vec![p];
        let bend = unit(add(
            comb,
            add(
                mul(DOWN, 0.51 + 0.23 * lock(0.)),
                mul(r.normal, 0.01 - 0.37 * front),
            ),
        ));
        let jitter = [dice.swing(), dice.swing(), dice.swing()];
        let curve = mul(cross(r.normal, comb), 0.23 * lock(6.));
        // Fewer rows turn more at each.
        let turn = 5. / (rows - 1) as f64;
        for k in 1..rows {
            let s = k as f64 / (rows - 1) as f64;
            v = unit(add(
                mix(v, bend, turn * (0.30 + 0.12 * s)),
                add(mul(jitter, 0.065), mul(curve, (PI * s).cos())),
            ));
            p = add(p, mul(v, step));
            p = self.shell.lift(p, (0.5 + 2.4 * s * top) * self.scale);
            path.push(p);
        }
        turn_crop(&mut path, &self.shell, r.rest, long, dice);
        self.emit(r, &mut path, dice, Lay::flat(0.3 + 0.06 * top, 0.5), None);
    }

    /// Straight hair, parted on one side, that falls past the ears.
    fn bob_guide(&self, r: &Root, dice: &mut Dice) -> BobGuide {
        let part = PART + 3.4 * noise(r.rest[1] / 11., 3.5, 2048) + 1.6 * dice.swing();
        // Hairs next to the part fall across it, so it shows only a thin line of scalp.
        let gap = (r.rest[0] - part).abs();
        let across = dice.next() < 0.45 * smooth(gap, 5., 0.5);
        let side = if (r.rest[0] > part) != across {
            1.
        } else {
            -1.
        };
        // The part ends at the crown. Hair behind it falls straight down the back.
        let back = smooth(r.rest[1], 30., 78.);
        // Hairs of one lock share their brightness and their length.
        let centre = lock_centre(r.rest, 5.5, 0xB0B);
        let mut own = lock_dice(centre, 0xB0B);
        let shade = own.between(0.82, 1.18);
        // The short side sweeps behind the ear. Longer locks remain
        // in front on the opposite side and the back rises at the nape.
        let tuck = 0.5 * (1. + side) * (1. - back);
        let front = smooth(r.rest[1], 28., -66.);
        let level = CENTRE[2] - BOB
            + 15. * own.swing()
            + 6. * dice.swing()
            + 9. * noise(r.rest[1] / 13., 0.5, 2048)
            + 14. * back
            + 10. * tuck
            - 13. * front * (1. - tuck);
        let along =
            (r.rest[2] - level).max(20.) * 1.12 + 0.72 * gap * smooth(r.rest[2], 1740., 1795.);
        // Short hairs need fewer points. All bend alike when their steps are alike.
        let rows = (along / 16.).clamp(6., 15.).ceil() as usize + 1;
        let step = along * self.scale / (rows - 1) as f64;
        let layer = 0.55 * own.next() + 0.45 * dice.next();
        let flyaway = if dice.next() < 0.024 {
            dice.between(2., 9.)
        } else {
            0.
        };
        // Where the front curls off a part, a full flyaway leaves a
        // strand suspended across the brow. Keep it near the lock until
        // the turn at the temple. The outer layers keep their free ends.
        let fringe = smooth(r.rest[1], -31., -65.) * smooth(r.rest[2], 1710., 1750.);
        let wave = (0.38 * own.swing() + 0.09 * dice.swing()) * (1. - 0.54 * fringe);
        let section = noise(centre[0] / 25., centre[1] / 19., 2048);
        let phase = TAU * own.next();
        let bend = own.swing();
        let root_wave = 0.17 * dice.swing();
        // Neighbouring hairs gather into locks that close towards their ends.
        let mut gather = mul(sub(centre, r.rest), self.scale);
        gather = mul(
            sub(gather, mul(r.normal, dot(gather, r.normal))),
            dice.between(0.45, 0.8),
        );
        let mut p = add(r.at, mul(r.normal, -0.4));
        // Only hair at the part grows sideways first. At the temple its
        // first tangent is already descending and swept behind the ear.
        let crown = smooth(r.rest[2], 1704., 1787.);
        let mut v = unit(add(
            mul(r.normal, 0.29 + 0.48 * crown),
            [
                side * crown * (1. - back),
                // Turn the first tangent along the forehead. A root beside
                // the part can otherwise descend over one eye on its own.
                0.24 + 0.9 * back + 0.19 * own.swing() + 0.44 * fringe + 0.53 * tuck,
                crown - 1.,
            ],
        ));
        let mut path = vec![p];
        let mut clears = vec![0.];
        // Distance run over the head so far. Hair rooted higher lies over hair rooted
        // lower, so a strand stands off the skin by as much as it has crossed.
        let mut run = 0.;
        let lock = noise(r.rest[0] / 8., (r.rest[1] + r.rest[2]) / 8., 2048);
        for k in 1..rows {
            let s = k as f64 / (rows - 1) as f64;
            let out = self.shell.out(p);
            // Away from the part on top, then straight down.
            let steep = smooth(dot(out, [0., 0., 1.]), 0.05, 0.95);
            let slide = [
                side * (0.35 + steep) * (1. - back) + 0.12 * lock * back,
                0.16 + 0.10 * lock + 1.1 * back + 0.23 * fringe,
                0.,
            ];
            let slide = sub(slide, mul(out, dot(slide, out)));
            let mut pull = add(mul(slide, steep), mul(DOWN, 1.15 - 0.85 * steep));
            // Keep the face open.
            let d = sub(p, self.shell.centre);
            let az = d[0].atan2(-d[1]).to_degrees();
            let open =
                smooth(az.abs(), 80., 62.) * smooth(-d[2], -(48. + 14. * fringe) * self.scale, 0.);
            let around = unit([-d[1], d[0], 0.]);
            let around = mul(around, if az >= 0. { 1. } else { -1. });
            // The hair changes direction above the ear while there is
            // room to turn. At the nape it is free to swing forward again.
            let height = d[2] / self.scale;
            let comb = smooth(height, 95., 38.)
                * smooth(height, -38., 5.)
                * smooth(az.abs(), 127. + 10. * section, 79.)
                * tuck;
            let curl = (phase + 1.3 * TAU * s).sin();
            // Neighbouring locks bow together, with a little finer curl
            // at their edges. Keep the initial parting clear of the eyes.
            let fall = smooth(s, 0.08, 0.36);
            let drift =
                fall * (0.24 * bend * (TAU * s).sin() + root_wave * (TAU * 2.1 * s + phase).sin());
            pull = add(
                pull,
                mul(
                    around,
                    (1.35 + 0.4 * lock) * open
                        + 1.45 * comb
                        + wave * curl
                        + drift
                        + fall * 0.39 * (height / 16. + 2.1 * section).sin(),
                ),
            );
            // The ends turn in under the jaw.
            pull = add(pull, mul(out, -1.1 * smooth(s, 0.66, 1.)));
            v = unit(add(mul(v, 0.9), mul(pull, 0.8)));
            let next = add(p, mul(v, step));
            run += step;
            // The ends are thinner than the hair over the skull, so they lie closer in.
            let stack = (0.09 * run).min(12. * self.scale)
                * (0.55 + 0.9 * layer)
                * (1. - 0.55 * smooth(s, 0.7, 1.));
            let stray = flyaway * (1. - 0.87 * fringe * smooth(s, 0.78, 0.51));
            let roll = 1. + fall * (0.21 * section + 0.19 * (height / 14. + 1.8 * section).cos());
            let clear =
                (0.6 + stray * (PI * s).sin()) * self.scale + stack * roll * (1. - 0.30 * comb);
            let next = self.shell.lift(next, clear);
            v = unit(sub(next, p));
            // Clearing an ear moves the hair outward once. It must not keep going.
            v = unit(sub(v, mul(out, 0.85 * dot(v, out).max(0.))));
            p = next;
            path.push(p);
            clears.push(clear);
        }
        for (k, (p, &clear)) in path.iter_mut().zip(&clears).enumerate().skip(1) {
            let s = k as f64 / (rows - 1) as f64;
            *p = self
                .shell
                .lift(add(*p, mul(gather, smooth(s, 0.08, 0.9))), clear);
        }
        // Bending is distributed along the lock. A projection at just
        // the first row over the pinna left a right angle above each ear.
        // Relax from both sides while retaining the exact root and tip.
        for _ in 0..4 {
            let mut left = path[0];
            for k in 1..rows - 1 {
                let mid = mix(left, path[k + 1], 0.5);
                left = path[k];
                path[k] = self.shell.lift(mix(left, mid, 0.64), clears[k]);
            }
        }
        // Hair is finer and denser on top, where it is seen strand by strand.
        let stray = flyaway > 0.;
        let lay = Lay {
            profile: WidthProfile::Fine,
            width: (0.72 - 0.29 * smooth(r.rest[2], 1735., 1775.))
                * dice.between(0.67, 1.18)
                * if stray { 0.54 } else { 1. },
            depth: 0.35 + 0.5 * layer,
            twist: 1.05 * dice.swing(),
            light: shade,
        };
        let wave = BobWave::new(layer, stray, &mut own, dice);
        BobGuide {
            path,
            step,
            lay,
            wave,
        }
    }

    fn bob(
        &mut self,
        r: &Root,
        dice: &mut Dice,
        guide: BobGuide,
        exposure: &[u8],
        controls: &mut Vec<(usize, f64)>,
    ) {
        let BobGuide {
            mut path,
            step,
            lay,
            wave,
        } = guide;
        wave.layer(&mut path, &self.shell);
        let bob::Rows {
            mut points,
            positions,
        } = wave.refine(&path, &self.shell, step, exposure, lay.twist);
        ease_nape(&self.shell, &mut points, &positions, step);
        let first = self.out.at.len();
        self.emit(r, &mut points, dice, lay, Some(&positions));
        let hinge = self.shell.centre[2] - HINGE * self.scale;
        let support = self.pinnae.support(&points, self.scale, hinge);
        // Only the original controls establish the shared hinge.
        // Both edges of a row take the strand's own share of swing.
        for (k, (guide, swing)) in support
            .swing(&points, &positions, step, self.scale)
            .enumerate()
        {
            let left = first + 2 * k;
            if positions[k].fract() == 0. {
                controls.push((left, guide));
            }
            for i in [left, left + 1] {
                self.out.loose[i] = [hinge - self.out.at[i][2], swing];
            }
        }
    }

    /// Chains through the middle of a bob, one for each direction that has enough loose hair.
    fn curtain(&self, controls: impl Iterator<Item = (usize, f64)>) -> Vec<Option<Chain>> {
        const LINKS: usize = 3;
        let link = (BOB - HINGE) * self.scale / LINKS as f64;
        let mut sums = vec![[([0.; 3], 0.); LINKS + 1]; SECTORS];
        for (i, free) in controls {
            let p = self.out.at[i];
            let drop = self.out.loose[i][0];
            let level = (drop / link).round();
            if free < 0.5
                || !(0. ..=LINKS as f64).contains(&level)
                || (drop / link - level).abs() > 0.35
            {
                continue;
            }
            let sector = (self.shell.locate(p).0 / TURNS as f64 * SECTORS as f64).round();
            let sum = &mut sums[sector as usize % SECTORS][level as usize];
            *sum = (add(sum.0, p), sum.1 + 1.);
        }
        sums.into_iter()
            .map(|levels| {
                levels.iter().all(|s| s.1 >= 60.).then(|| {
                    let at: Vec<Point> = levels.iter().map(|s| mul(s.0, 1. / s.1)).collect();
                    // The hair under the middle of the curtain reaches down to the skin.
                    let clear = at.iter().map(|&p| self.shell.gap(p) - 0.3).collect();
                    Chain {
                        at,
                        step: link,
                        clear,
                        stiff: 12.,
                        damping: 0.32,
                    }
                })
            })
            .collect()
    }

    /// The one or two chains that carry a point, by direction around the head.
    fn carriers(&self, chains: &[Option<Chain>], p: Point) -> [(usize, f64); 2] {
        if chains.len() == 1 {
            return [(0, 1.), (0, 0.)];
        }
        let x = self.shell.locate(p).0 / TURNS as f64 * SECTORS as f64;
        let f = x - x.floor();
        let (a, b) = (x as usize % SECTORS, (x as usize + 1) % SECTORS);
        match (&chains[a], &chains[b]) {
            (Some(_), Some(_)) => [(a, 1. - f), (b, f)],
            (Some(_), None) => [(a, 1.), (a, 0.)],
            (None, Some(_)) => [(b, 1.), (b, 0.)],
            (None, None) => {
                let away = |i: usize| {
                    let d = (i as f64 - x).abs();
                    d.min(SECTORS as f64 - d)
                };
                let near = (0..SECTORS)
                    .filter(|&i| chains[i].is_some())
                    .min_by(|&i, &j| away(i).total_cmp(&away(j)));
                [(near.unwrap_or(0), 1.), (0, 0.)]
            }
        }
    }

    /// Hand the loose points over from the head to the chains that carry them.
    fn bind_loose(&mut self, chains: &[Option<Chain>], head: u8) {
        let mut first = vec![0; chains.len()];
        let mut next = JOINTS;
        for (f, c) in first.iter_mut().zip(chains) {
            *f = next;
            next += c.as_ref().map_or(0, Chain::links);
        }
        for i in (0..self.out.at.len()).step_by(2) {
            let [left, free] = self.out.loose[i];
            if free <= 0. {
                continue;
            }
            // Choose the carriers at the middle. Picking them at the
            // two edges can put one side on a different swinging link.
            let drop = 0.5 * (left + self.out.loose[i + 1][0]);
            let centre = mix(self.out.at[i], self.out.at[i + 1], 0.5);
            let mut held = vec![(head, 1. - free)];
            for (c, share) in self.carriers(chains, centre) {
                let Some(chain) = &chains[c] else { continue };
                // A link carries the points at its middle, and shares those near its ends.
                let along = (drop / chain.step - 0.5).clamp(-1., chain.links() as f64 - 1.);
                let f = along - along.floor();
                for (k, w) in [(along.floor(), 1. - f), (along.floor() + 1., f)] {
                    let joint = if k < 0. {
                        head
                    } else {
                        (first[c] + k as usize) as u8
                    };
                    let w = w * share * free;
                    match held.iter_mut().find(|h| h.0 == joint) {
                        Some(h) => h.1 += w,
                        None if w > 0. => held.push((joint, w)),
                        None => {}
                    }
                }
            }
            self.out.carry_row(i, self.growth.style, held);
        }
    }

    /// Comb from the scalp into the band. Equal steps along the chord
    /// would bunch up near the tie and skip over the top of the skull.
    fn pulled(&mut self, r: &Root, dice: &mut Dice, tie: Point) {
        const INTERVALS: usize = 32;
        let layer = dice.next();
        let start = add(r.at, mul(r.normal, -0.4));
        let spread = [dice.swing(), 0., dice.swing()];
        let goal = add(tie, mul(spread, 6.5 * self.scale));
        let strand = unit(sub(goal, start));
        let flyaway = dice.next() < 0.033;
        let phase = TAU * dice.next();
        let patch = noise(r.rest[0] / 7., (r.rest[1] - r.rest[2]) / 7., 2048);
        let stroke = dice.between(0.35, 1.1) + if flyaway { 2.6 } else { 0. };
        let clear = |s: f64| {
            let height = 0.5 + (0.6 + 2.6 * layer) * smooth(s, 0., 0.3);
            let arch = stroke * (PI * s).sin() * (1. + 0.55 * (TAU * 3. * s + phase).sin());
            (height + arch) * self.scale
        };
        let mut guide = [start; INTERVALS + 1];
        let mut run = [0.; INTERVALS + 1];
        for k in 1..=INTERVALS {
            let s = k as f64 / INTERVALS as f64;
            let p = mix(start, goal, s);
            let across = unit(cross(self.shell.out(p), strand));
            let curl = (PI * s).sin() * (2.3 * patch + stroke * (TAU * 1.7 * s + phase).sin());
            guide[k] = self
                .shell
                .lift(add(p, mul(across, self.scale * curl)), clear(s));
            run[k] = run[k - 1] + dist(guide[k - 1], guide[k]);
        }
        let spacing = if flyaway { 6. } else { 18. };
        // Redistribute the guide's samples, with at least four segments
        // for the turn into the band and at most the guide's resolution.
        let intervals = (run[INTERVALS] / (spacing * self.scale))
            .ceil()
            .clamp(4., INTERVALS as f64) as usize;
        // Near the hairline, take shorter steps where a strand first
        // leaves the skin. Keep the same number of rows and let the
        // spacing return to normal at the tie.
        let (margin, fineness) = self.growth.pulled_edge(r.rest);
        let edge = smooth(margin, 23., 7.);
        let mut path = Vec::with_capacity(intervals + 1);
        let mut position = [0.; INTERVALS + 1];
        position[intervals] = 1.;
        path.push(start);
        for (k, pos) in position.iter_mut().enumerate().take(intervals).skip(1) {
            *pos = pulled_distance(k as f64 / intervals as f64, edge);
            let wanted = run[INTERVALS] * *pos;
            let i = run.partition_point(|&d| d < wanted).clamp(1, INTERVALS);
            let span = run[i] - run[i - 1];
            let f = if span > 0. {
                (wanted - run[i - 1]) / span
            } else {
                0.
            };
            let p = mix(guide[i - 1], guide[i], f);
            let s = ((i - 1) as f64 + f) / INTERVALS as f64;
            // Fine hairs can bend away from the comb at the root.
            // Fade the bend before they gather at the band.
            let mm = wanted / self.scale;
            let across = unit(cross(self.shell.out(p), strand));
            let bow =
                edge * smooth(mm, 0., 9.) * smooth(mm, 38., 13.) * 1.5 * (phase + 0.091 * mm).sin();
            let p = add(p, mul(across, self.scale * bow));
            path.push(self.shell.lift(p, clear(s)));
        }
        path.push(guide[INTERVALS]);
        bend_pulled(
            &mut path,
            &self.shell,
            self.growth.pulled_bend(r.rest),
            phase,
        );
        if flyaway {
            settle_flyaway(&mut path, &self.shell, phase, dice);
        }
        let width = if flyaway {
            0.26
        } else {
            dice.between(0.65, 0.91)
        };
        let lay = Lay {
            profile: WidthProfile::Fine,
            width: width * fineness,
            depth: 0.45 + 0.45 * layer,
            twist: 0.46 * dice.swing(),
            light: 1. + 0.12 * patch,
        };
        self.emit(r, &mut path, dice, lay, Some(&position[..=intervals]));
    }

    /// A curl spirals around a slightly bowed lock. The roots share a
    /// direction and a reach, with individual pitches, tapers and turns.
    fn coil(&mut self, r: &Root, dice: &mut Dice, layer: CoilLayer) {
        // The inner curls spread more across the scalp and make fewer
        // turns. Give each turn about eight rows in either layer.
        let (rows, reach, spread) = match layer {
            CoilLayer::Outer => (24, 1., 1.),
            CoilLayer::Short => (11, 0.35, 1.3),
        };
        let [a, b, c] = r.rest;
        let patch = |i: f64| noise(a / 9. + 73. * i, (b - c) / 9., 2048);
        let edge = self.growth.cover(r.rest);
        let long = (15. + 20. * smooth(c, 1640., 1760.))
            * edge
            * (1. + 0.22 * patch(0.))
            * dice.between(0.65, 1.06)
            * reach;
        let lean = [
            0.32 * patch(1.) + 0.16 * dice.swing(),
            0.28 * patch(2.) + 0.16 * dice.swing(),
            0.22 * patch(3.) + 0.14 * dice.swing(),
        ];
        let axis = unit(add(mix(r.normal, self.shell.out(r.at), 0.5), lean));
        let x = unit(cross(axis, [0.31, 0.95, 0.12]));
        let y = cross(axis, x);
        let turns = match layer {
            CoilLayer::Outer => 1.45 + 1.26 * smooth(long, 7., 31.),
            CoilLayer::Short => 1.32,
        } * dice.between(0.84, 1.13);
        let phase = TAU * dice.next();
        let hand = if patch(4.) + 0.44 * dice.swing() < 0. {
            -1.
        } else {
            1.
        };
        let radius = dice.between(1.4, 2.62) * (0.45 + 0.55 * edge) * spread;
        let ellipse = dice.between(0.71, 1.12);
        let bend = mul(add(mul(x, patch(5.)), mul(y, patch(6.))), 0.16 * long);
        let mut path: Vec<Point> = (0..rows)
            .map(|k| {
                let s = k as f64 / (rows - 1) as f64;
                let angle = phase + hand * (TAU * turns * s + 0.33 * (TAU * s + phase).sin());
                let wide = radius * smooth(s, 0., 0.18) * (1. + 0.24 * (TAU * s - phase).sin());
                let loop_at = add(
                    mul(x, wide * angle.cos()),
                    mul(y, wide * ellipse * angle.sin()),
                );
                let along = add(mul(axis, long * s - 0.4), mul(bend, s * (2. - s)));
                let p = add(r.at, mul(add(along, loop_at), self.scale));
                // A wide loop on a leaning axis must not dip back into the skin.
                let sunk = -dot(sub(p, r.at), r.normal);
                add(p, mul(r.normal, if k == 0 { 0. } else { sunk.max(0.) }))
            })
            .collect();
        let lay = Lay {
            profile: WidthProfile::Full,
            width: dice.between(0.32, 0.69),
            depth: 0.23,
            twist: dice.swing(),
            light: 1. + 0.17 * patch(7.),
        };
        self.emit(r, &mut path, dice, lay, None);
    }

    /// Fibres from the upper and lower banks converge as they turn
    /// towards the temple. Curve the tips back towards the fitted skin.
    fn brow(&mut self, r: &Root, dice: &mut Dice) {
        let side = r.rest[0].signum();
        let (u, off) = self.growth.brow_position(r.rest);
        let inner = smooth(u, 0.37, -0.06);
        let outer = smooth(u, 0.51, 0.99);
        let bank = (off / 3.8).clamp(-1., 1.);
        // Keep a loose family of shafts together for a few millimetres.
        // The lower rows climb into the upper ones then comb outwards.
        let group = noise(r.rest[0] / 2.76, r.rest[2] / 2.23, 2048);
        let angle =
            0.22 + 1.05 * inner - 0.46 * outer - 0.69 * bank + 0.29 * dice.swing() + 0.29 * group;
        let curl = 0.34 + 0.61 * inner - 0.23 * bank + 0.22 * dice.swing();
        let run = (4.94 + 2.77 * bell(u, 0.48, 0.39) + 0.86 * outer)
            * (1. - 0.19 * self.growth.child)
            * dice.between(0.63, 1.14)
            * self.scale;
        let lift = dice.between(0.31, 0.84) * self.scale;
        let mut path = [r.at; 5];
        path[0][1] += 0.13 * self.scale;
        let mut along = r.at;
        for (k, point) in path.iter_mut().enumerate().skip(1) {
            let s = k as f64 / 4.;
            let (dz, dx) = (angle - (s - 0.125) * curl).sin_cos();
            along[0] += side * run * 0.25 * dx;
            along[2] += run * 0.25 * dz;
            *point = along;
            let Some(front) = self.lids.front(*point) else {
                return;
            };
            point[1] = front - (0.31 * self.scale + lift * s * (2.6 - 2.4 * s));
        }
        let chance = self.growth.brow_grey;
        let colour = mul(
            self.growth.pigment(dice, HAIR_MM, chance),
            dice.between(0.56, 1.12),
        );
        let look = Look {
            width: dice.between(0.068, 0.126) * self.scale,
            taper: 0.155,
            root: mul(colour, 0.68),
            tip: mul(colour, 1.26),
            twist: 0.,
        };
        let (j, w) = self.bind(r.bind);
        let j = j.to_vec();
        let first = self.out.at.len();
        self.out.push(&path, |_, _| [0., -1., 0.], &look, (&j, w));
        self.out.brows += 1;
        self.out.rooted(first, r.rest, r.at, None);
    }
}

impl Growth {
    /// Fraction along the brow and offset in mm from its rest line.
    fn brow_position(&self, [x, _, z]: Point) -> (f64, f64) {
        (
            (x.abs() - 13.6) / 36.7,
            z - 1688.3 - brow_line(x, self.arch, self.rise),
        )
    }

    fn brow_density(&self, p: Point) -> f64 {
        let (u, off) = self.brow_position(p);
        if p[1] > -32. || !(-0.04..1.05).contains(&u) {
            return 0.;
        }
        let half = (4.18 - 2.66 * smooth(u, 0.4, 1.)) * (1. - 0.24 * self.arch - 0.12 * self.child);
        let extent = smooth(u, -0.04, 0.15) * smooth(u, 1.04, 0.82);
        let bank = smooth(
            (off - 0.44 * noise(7. * u, p[0].signum(), 2048)).abs(),
            half + 1.18,
            half - 1.25,
        );
        (2.16 - 0.48 * self.child) * extent * bank
    }
}

/// Whether a solid is of this kind. Its first section names it.
fn is(part: &Part, kind: &str) -> bool {
    part.sections[0].name.starts_with(kind)
}

/// All hair of one head, ready to be drawn.
pub(super) struct Drawn {
    /// Empty when the brows and lashes have their own moving mesh
    /// and the subject has no scalp hair.
    pub fixed: Option<(Value, Sway)>,
    /// Brows and lashes with their shapes, when the face acts.
    pub moving: Option<(Value, Shapes)>,
}

/// Build all hair as one mesh primitive that uses `material`, or as two when the face acts.
pub(super) fn primitive(
    body: &Body,
    parts: &[Part],
    growth: &Growth,
    acting: Option<(&Acting, &[Bend])>,
    material: usize,
    data: &mut Buffer,
) -> Option<Drawn> {
    let (mut hair, sway) = grow(body, parts, growth)?;
    let moving = acting
        .filter(|_| !hair.strands.is_empty())
        .map(|(a, face)| {
            let first = hair.strands.first().map_or(hair.at.len(), |s| s.points[0]);
            let own = hair.split_off(first);
            let shapes = a.strands(face, &own.strands, first, &own.at, &own.normal, data);
            (write(own, material, data), shapes)
        });
    Some(Drawn {
        fixed: (!hair.faces.is_empty()).then(|| {
            let mut draw = write(hair, material, data);
            if growth.style != Hair::None {
                // The scalp topology changes independently of the body fit.
                draw["extras"]["groom"] = json!("frankenpeople.groom/2");
            }
            (draw, sway)
        }),
        moving,
    })
}

/// Every strand of scalp hair, brow and lash on the fitted head, in millimetres, and the
/// chains that carry the loose ones.
fn grow(body: &Body, parts: &[Part], growth: &Growth) -> Option<(Ribbons, Sway)> {
    let face = parts.iter().find(|p| is(p, "face"))?;
    let skin = fitted(body, face);
    let ns = normals(&skin, &face.faces);
    let place = |p: Point| mul(body.shape.map(Region::Head, mul(p, 0.001)), 1000.);
    let centre = place(CENTRE);
    let scale = dist(place([0., 10., 1790.]), centre) / 78.;
    // Loose hair falls over the ears. Short and tied hair passes behind them.
    let loose = matches!(growth.style, Hair::Bob | Hair::Auto);
    let solid = if loose {
        &skin[..]
    } else {
        &skin[..face.sections[0].vertices]
    };
    // Both ears follow the skull in the mesh of the head.
    let skull = face.sections[0].vertices;
    let skin_at = |i: usize| (skin[i], ns[i]);
    let mut g = Groomer {
        growth,
        shell: Shell::new(centre, scale, solid),
        under: loose.then(|| Shell::new(centre, scale, &skin[..skull])),
        ears: Guard::new((skull..skin.len()).map(skin_at)),
        pinnae: if growth.style == Hair::None {
            pinna::Pinnae::default()
        } else {
            pinna::Pinnae::new(face, &skin)
        },
        lids: lids::Lids::new(face, &skin),
        face,
        scale,
        whorl: place(WHORL),
        out: Ribbons::default(),
    };
    let mut chains = Vec::new();
    let dense = |per_mm2: f64| move |p: Point| per_mm2 * growth.cover(p);
    let thin = 1. - 0.25 * growth.child;
    match growth.style {
        Hair::None => {}
        Hair::Crop => {
            let wanted = |p: Point| 1.05 * thin * growth.faded(p);
            for (r, mut dice) in g.roots(&skin, &ns, 0xC209, wanted) {
                g.crop(&r, &mut dice);
            }
        }
        Hair::Bob | Hair::Auto => {
            // Roots crowd on top, and most of all along the part.
            let parted = |p: Point| {
                let top = smooth(p[2], 1735., 1775.);
                let line = bell(p[0], PART, 7.) * smooth(p[1], 70., 30.);
                0.21 * thin * growth.cover(p) * (1. + 1.18 * top + 1.65 * line)
            };
            let guides: Vec<_> = g
                .roots(&skin, &ns, 0xB0B0, parted)
                .into_iter()
                .map(|(r, mut dice)| {
                    let guide = g.bob_guide(&r, &mut dice);
                    (r, dice, guide)
                })
                .collect();
            let exposure = bob::exposure(
                &g.shell,
                guides.iter().map(|(_, _, guide)| guide.path.as_slice()),
            );
            let mut by_segment = exposure.as_slice();
            let count = exposure.len() + guides.len();
            let mut controls = Vec::with_capacity(count);
            for (r, mut dice, guide) in guides {
                let (samples, rest) = by_segment.split_at(guide.path.len() - 1);
                g.bob(&r, &mut dice, guide, samples, &mut controls);
                by_segment = rest;
            }
            debug_assert_eq!(controls.len(), count);
            chains = g.curtain(
                controls
                    .into_iter()
                    .flat_map(|(i, free)| [(i, free), (i + 1, free)]),
            );
        }
        Hair::Ponytail => {
            let tie = place([0., 104., 1738.]);
            let tie = add(g.shell.lift(tie, 5. * scale), [0., 1., 0.]);
            let mut nearest = (f64::INFINITY, 0);
            for (r, mut dice) in g.roots(&skin, &ns, 0x9011, dense(0.27 * thin)) {
                g.pulled(&r, &mut dice, tie);
                let d = dist(r.at, tie);
                if d < nearest.0 {
                    nearest = (d, r.bind);
                }
            }
            chains = vec![Some(g.tail(tie, nearest.1))];
        }
        Hair::Coils => {
            for (r, mut dice) in g.roots(&skin, &ns, 0xC011, dense(0.17 * thin)) {
                g.coil(&r, &mut dice, CoilLayer::Outer);
            }
            // Flip bit 7 in the seed, leaving the low bits for the
            // strand index within the triangle. The outer curls keep
            // their original roots, shape and colour draws.
            let short = |p| thin * growth.short_coils(p);
            for (r, mut dice) in g.roots(&skin, &ns, 0xC091, short) {
                g.coil(&r, &mut dice, CoilLayer::Short);
            }
        }
    }
    if chains.iter().any(Option::is_some) {
        g.bind_loose(&chains, body.index("head").ok()? as u8);
    }
    if growth.style != Hair::None {
        let edge = |p| thin * growth.fringe_density(p);
        for (r, mut dice) in g.roots(&skin, &ns, 0xED6E, edge) {
            g.fringe(&r, &mut dice);
        }
    }
    let banks: Vec<_> = parts
        .iter()
        .filter(|p| is(p, "film"))
        .map(|p| lids::centreline(&fitted(body, p)))
        .collect();
    for (r, mut dice) in g.roots(&skin, &ns, 0xB203 ^ growth.follicles, |p| {
        growth.brow_density(p)
    }) {
        let Some(upper) = banks.iter().find(|u| u[0][0] * r.at[0] > 0.) else {
            continue;
        };
        if dice.next() < lids::brow_bed(upper, r.at) {
            g.brow(&r, &mut dice);
        }
    }
    for part in parts {
        let upper = is(part, "film");
        if upper || is(part, "tear") {
            g.lashes(part, &fitted(body, part), upper);
        }
    }
    let sway = Sway {
        chains: chains.into_iter().flatten().collect(),
        shell: g.shell,
        levels: [
            body.joints[body.index("neck03").ok()?].head_m[2] * 1000.,
            body.joints[body.index("neck01").ok()?].head_m[2] * 1000.,
        ],
    };
    Some((g.out, sway))
}

/// Round weights to 16 bits so that they still add up to exactly one.
fn whole(joints: &mut [u8], w: [f64; 4]) -> [f64; 4] {
    let mut n = w.map(|x| (x * 65535.).round());
    let largest = (0..4).fold(0, |a, i| if n[i] > n[a] { i } else { a });
    n[largest] += 65535. - n.iter().sum::<f64>();
    // A nonzero influence can round away at the boundary of a lock.
    // The corresponding JOINTS_0 slot must be empty in the packed GLB.
    for (joint, weight) in joints.iter_mut().zip(n) {
        if weight == 0. {
            *joint = 0;
        }
    }
    n.map(|x| x / 65535.)
}

/// One triangle strip for the separate scalp. Repeat both ends at a break so all four
/// triangles across the gap have zero area. An even number of points per ribbon, plus
/// two repeats, keeps the winding of the next root. The original quads are unchanged.
fn scalp_strip(quads: &[u32]) -> Vec<u32> {
    let (steps, end) = quads.as_chunks::<6>();
    debug_assert!(end.is_empty());
    let mut strip = Vec::with_capacity(2 * steps.len());
    for &[a, b, c, d, e, f] in steps {
        debug_assert_eq!([b, c, d, e, f], [a + 1, a + 2, a + 2, a + 1, a + 3]);
        if let Some(&last) = strip.last() {
            if last != b {
                debug_assert_eq!(last + 1, a);
                strip.extend([last, a, a, b]);
            }
        } else {
            strip.extend([a, b]);
        }
        strip.extend([c, f]);
    }
    strip
}

fn write(mut r: Ribbons, material: usize, data: &mut Buffer) -> Value {
    let (links, tail) = r.joints.as_chunks_mut::<4>();
    debug_assert!(tail.is_empty());
    debug_assert_eq!(links.len(), r.weights.len());
    for (joints, weights) in links.iter_mut().zip(&mut r.weights) {
        *weights = whole(joints, *weights);
    }
    // Mixed primitives keep the indexed brow and lash quads used by the attachment checks.
    let scalp = r.strands.is_empty();
    let order = if scalp {
        scalp_strip(&r.faces)
    } else {
        r.faces
    };
    let faces: Vec<u8> = order.iter().flat_map(|i| i.to_le_bytes()).collect();
    let attributes = json!({
        "POSITION":data.floats(r.at.iter().map(|&p| y_up(mul(p, 0.001))),"VEC3",true,true),
        "NORMAL":data.floats(r.normal.iter().map(|&n| y_up(n)),"VEC3",true,false),
        "COLOR_0":data.shares(r.colour.iter().map(|&[r, g, b]| [r, g, b, 1.])),
        "JOINTS_0":data.write(&r.joints,"VEC4",5121,r.at.len(),Some(34962)),
        "WEIGHTS_0":data.shares(r.weights),
    });
    let indices = data.write(&faces, "SCALAR", 5125, order.len(), Some(34963));
    let mut draw = json!({"attributes":attributes,"indices":indices,"material":material,"extras":{"part":"hair","brows":r.brows}});
    if scalp {
        draw["mode"] = json!(5);
    }
    draw
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Appearance, EXAMPLE_ADULT, EXAMPLE_CHILD, Pose, Sample, parse};
    use std::collections::HashSet;

    const WOMAN: &str = "26y woman 165cm 60kg";

    #[test]
    fn a_loose_row_keeps_the_original_share_of_neck_motion() {
        let root = [0.25, 0.75, 0., 0.];
        let mut r = Ribbons {
            joints: [4, 5, 0, 0].repeat(6),
            weights: vec![root; 6],
            ..Ribbons::default()
        };
        // Fully held, halfway onto one moving link, and hanging from a band.
        r.carry_row(0, Hair::Bob, vec![(5, 1.)]);
        r.carry_row(2, Hair::Bob, vec![(5, 0.5), (8, 0.5)]);
        r.carry_row(4, Hair::Ponytail, vec![(5, 0.5), (8, 0.5)]);
        for side in 0..2 {
            assert_eq!(r.weights[side], root);
            let i = 2 + side;
            assert_eq!(&r.joints[4 * i..4 * i + 4], &[8, 5, 4, 0]);
            assert_eq!(r.weights[i], [0.5, 0.375, 0.125, 0.]);
            let j = 4 + side;
            assert_eq!(&r.joints[4 * j..4 * j + 4], &[5, 8, 0, 0]);
            assert_eq!(r.weights[j], [0.5, 0.5, 0., 0.]);
        }
    }

    #[test]
    fn a_ribbon_keeps_its_width_across_an_unreliable_facing() {
        let look = Look {
            width: 0.6,
            taper: 1.,
            root: [0.; 3],
            tip: [1.; 3],
            twist: 0.,
        };
        let mut ribbons = Ribbons::default();
        // At the second row the face swings to the opposite side.
        // At the third it points straight down the strand.
        let path = [[0., 0., 0.], [1., 0., 0.], [2., 0., 0.], [3., 0., 0.]];
        let facing = [[0., 0., 1.], [0., 0., -1.], [1., 0., 0.], [0., 0., 1.]];
        ribbons.push(&path, |k, _| facing[k], &look, (&[0; 4], [1., 0., 0., 0.]));
        assert_eq!(ribbons.at.len(), 8);
        let (pairs, remainder) = ribbons.at.as_chunks::<2>();
        assert!(remainder.is_empty());
        for (i, pair) in pairs.iter().enumerate() {
            assert_eq!(middle(pair), path[i]);
            assert_eq!(sub(pair[1], pair[0]), [0., -0.6, 0.]);
        }
        assert!(ribbons.normal.iter().all(|n| n[2] > 0.));
    }

    #[test]
    fn an_easy_bend_keeps_the_authored_twist() {
        let run = [0., 0., -2.];
        let along = [0., 0., -1.];
        let previous = [1., 0., 0.];
        let side = unit([1., 1., 0.]);
        assert_eq!(follow_edges(run, along, previous, side, [0.17, 0.12]), None);
        assert_eq!(
            follow_edges(run, along, previous, mul(side, -1.), [0.17, 0.12]),
            Some(side)
        );
        let turn = follow_edges(run, along, previous, [0., 1., 0.], [0.17, 0.12]);
        assert_eq!(turn, Some(previous));
    }

    #[test]
    fn a_tight_curl_can_tilt_a_row_out_of_the_next_section() {
        // The previous width lies along the new tangent. Restricting
        // the next width to its normal plane would turn it at least 90°.
        let along = [0., 0., 1.];
        let previous = along;
        let side = [0., 1., 0.];
        for run in [[1., 0., -1.], [1., 0., 0.], [1., 0., 1.]] {
            let [a, b] = [0.31, 0.30];
            let next = follow_edges(run, along, previous, side, [a, b]).unwrap();
            let left = mul(previous, -a);
            let right = mul(previous, a);
            let end_l = sub(run, mul(next, b));
            let end_r = add(run, mul(next, b));
            let first = unit(cross(sub(right, left), sub(end_l, left)));
            let last = unit(cross(sub(right, end_l), sub(end_r, end_l)));
            assert!(dot(previous, next) >= 0.25);
            assert!(dot(first, last) >= 0.25);
            assert!(dot(next, along) < 1.);
            assert!((dist(end_l, end_r) - 2. * b).abs() < 1e-12);
        }
    }

    #[test]
    fn strip_keeps_winding_and_never_draws_between_roots() {
        // Three ribbons with two, one and three segments.
        let quads: Vec<_> = [0, 2, 6, 10, 12, 14]
            .into_iter()
            .flat_map(|a| [a, a + 1, a + 2, a + 2, a + 1, a + 3])
            .collect();
        let strip = scalp_strip(&quads);
        assert_eq!(strip.len(), 18 + 4);
        let mut faces = Vec::new();
        for (i, tri) in strip.windows(3).enumerate() {
            let [a, b, c] = [tri[0], tri[1], tri[2]];
            if a != b && a != c && b != c {
                faces.extend(if i % 2 == 0 { [a, b, c] } else { [b, a, c] });
            }
        }
        assert_eq!(faces, quads);
    }

    #[test]
    fn account_for_the_rising_hairline_on_both_sides_of_each_ear() {
        let g = Growth::new(&body("34y man 178cm 78kg", Hair::Ponytail, Tone::Warm));
        for side in [-1., 1.] {
            for az in [57_f64, 114.] {
                let angle = az.to_radians();
                let p = [
                    side * 76. * angle.sin(),
                    CENTRE[1] - 76. * angle.cos(),
                    g.margin_height(az) + 14.,
                ];
                let height = g.inside(p);
                let (margin, width) = g.pulled_edge(p);
                assert!(width > 0. && width < 1.);
                assert!(
                    height > 8. && margin > 0. && margin < height * 0.5,
                    "{az} {height} {margin}"
                );
            }
        }
    }

    #[test]
    fn the_centre_of_the_nape_keeps_its_vertical_fade() {
        let g = Growth::new(&body(WOMAN, Hair::Ponytail, Tone::Warm));
        let behind = |z| [0., 90., z];
        assert_eq!(g.pulled_edge(behind(1584.)), (0., 1.));
        for mm in 0..50 {
            let p = behind(1590. + f64::from(mm));
            assert_eq!(g.pulled_edge(p), (g.inside(p).max(0.), 1.));
        }
    }

    #[test]
    fn brush_fine_hairs_only_on_the_pulled_forehead() {
        let front = [0., -75., 1756.];
        let back = [0., 90., 1599.];
        let side = [75., 10., 1699.];
        let pulled = Growth::new(&body(WOMAN, Hair::Ponytail, Tone::Warm));
        let grey = Growth::new(&body("68y woman 165cm 60kg", Hair::Ponytail, Tone::Brown));
        let bob = Growth::new(&body(WOMAN, Hair::Bob, Tone::Warm));
        let mut count = 0;
        for seed in 0..128 {
            let dice = Dice::new(seed);
            let brushed = pulled.brushed_back(front, &dice);
            count += usize::from(brushed);
            assert_eq!(brushed, grey.brushed_back(front, &dice));
            assert!(!pulled.brushed_back(back, &dice));
            assert!(!pulled.brushed_back(side, &dice));
            assert!(!bob.brushed_back(front, &dice));
        }
        assert!((1..128).contains(&count));
    }

    #[test]
    fn pulled_strands_cross_at_both_margins_and_keep_the_comb_at_the_ear() {
        let g = Growth::new(&body(WOMAN, Hair::Ponytail, Tone::Warm));
        let strand = |angle: f64, height| {
            let a = angle.to_radians();
            [
                80. * a.sin(),
                CENTRE[1] - 80. * a.cos(),
                g.margin_height(angle) + height,
            ]
        };
        for angle in [0., 22., 138., 162., 180.] {
            assert_eq!(g.pulled_bend(strand(angle, 1.)), 1.);
            assert_eq!(g.pulled_bend(strand(angle, 30.)), 0.);
        }
        for angle in [48., 72., 94., 105.] {
            assert_eq!(g.pulled_bend(strand(angle, 1.)), 0.);
        }
        let middle = g.pulled_bend(strand(120., 1.));
        assert!(middle > 0. && middle < 1.);
    }

    #[test]
    fn pulled_bend_fades_before_the_band_and_scales_with_the_head() {
        let turn = |scale: f64, strength, phase| {
            let shell = Shell::new([0.; 3], scale, &[]);
            let mut path = [0., 8., 18., 32., 40.].map(|x| mul([x, 0., 100.], scale));
            let before = path;
            bend_pulled(&mut path, &shell, strength, phase);
            assert_eq!(path[0], before[0]);
            assert_eq!(path[3..], before[3..]);
            path
        };
        let straight = turn(1., 0., 0.);
        let first = turn(1., 1., 0.);
        let other = turn(1., 1., PI);
        assert_ne!(first[1], straight[1]);
        assert_ne!(first[1], other[1]);
        for scale in [0.65, 1., 1.35] {
            for (p, q) in first.into_iter().zip(turn(scale, 1., 0.)) {
                assert!(length(sub(mul(p, scale), q)) < 1e-10);
            }
        }
    }

    #[test]
    fn only_high_wisps_dip_towards_the_crown() {
        let adjust = |scale: f64, gap: f64, crown: bool, seed| {
            let mut shell = Shell::new([0.; 3], scale, &[]);
            shell.radius.fill(100. * scale);
            let mut path = [-0.62_f64, -0.47, -0.41, 0., 0.33, 0.45, 0.59].map(|a| {
                let mut ray = [a.sin(), 0., a.cos()];
                if !crown {
                    ray.swap(1, 2);
                }
                mul(ray, (100. + gap) * scale)
            });
            let before = path;
            settle_flyaway(&mut path, &shell, 0., &Dice::new(seed));
            assert_eq!(path[..3], before[..3]);
            assert_eq!(path[5..], before[5..]);
            if !crown || gap < 3. {
                assert_eq!(path, before);
            } else {
                let after = shell.gap(path[3]) / scale;
                assert!(after >= 3. && after < gap);
                assert!(gap - after <= 2.4 * 0.78);
                assert_eq!(path[3][..2], before[3][..2]);
            }
            path
        };
        let first = adjust(1., 6., true, 5);
        assert_ne!(first, adjust(1., 6., true, 6));
        for scale in [0.65, 1., 1.35] {
            adjust(scale, 2., true, 5);
            adjust(scale, 6., false, 5);
            adjust(scale, 3.2, true, 5);
            for (p, q) in first.into_iter().zip(adjust(scale, 6., true, 5)) {
                assert!(dist(mul(p, scale), q) < 1e-10);
            }
        }
    }

    #[test]
    fn pulled_rows_start_close_to_the_skin_then_gather_at_the_same_tie() {
        for i in 0..=16 {
            let edge = i as f64 / 16.;
            for steps in 4..=32 {
                let n = steps as f64;
                let pos = |k| pulled_distance(k as f64 / n, edge);
                assert_eq!(pos(0), 0.);
                assert_eq!(pos(steps), 1.);
                for k in 1..=steps {
                    let stride = (pos(k) - pos(k - 1)) * n;
                    assert!((0.2..=19. / 15.).contains(&stride));
                    if i == 0 {
                        assert_eq!(pos(k), k as f64 / n);
                    }
                }
                if i == 16 {
                    assert!(pos(1) * n < 0.56);
                }
            }
        }
    }

    #[test]
    fn long_locks_taper_by_guide_distance_even_on_uneven_rows() {
        let positions = [0., 0.25, 0.5, 1., 2.];
        let path = positions.map(|s| [0., 0., 12. * s]);
        let draw = |profile| {
            let mut strips = Ribbons::default();
            let look = Look {
                width: 1.,
                taper: 0.11,
                root: [0.; 3],
                tip: [1.; 3],
                twist: 0.,
            };
            strips.push_spaced(
                &path,
                Some(&positions),
                profile,
                |_, _| [1., 0., 0.],
                &look,
                (&[0; 4], [1., 0., 0., 0.]),
            );
            let mut widths = [0.; 5];
            for (i, p) in path.iter().enumerate() {
                let a = strips.at[2 * i];
                let b = strips.at[2 * i + 1];
                assert_eq!(mix(a, b, 0.5), *p);
                widths[i] = dist(a, b);
            }
            widths
        };
        let fine = draw(WidthProfile::Fine);
        let full = draw(WidthProfile::Full);
        assert_eq!((fine[0], full[0]), (0.5, 1.));
        for widths in [fine, full] {
            assert!(widths.windows(2).all(|w| w[0] > w[1]));
            assert!((widths[4] - 0.11).abs() < 1e-12);
        }
        assert!((fine[2] - 0.49390625).abs() < 1e-12);
        // The fourth row is halfway along this guide.
        assert!((fine[3] - 0.461).abs() < 1e-12);
        assert!((full[3] - 0.7775).abs() < 1e-12);
        for i in 0..4 {
            assert!(fine[i] < full[i]);
        }
    }

    #[test]
    fn unused_links_are_zero_after_quantizing_loose_strands() {
        let mut joints = [103, 118, 121, 115];
        let weights = whole(&mut joints, [0.5, 0.000001, 0., 0.499999]);
        assert_eq!(joints, [103, 0, 0, 115]);
        assert_eq!(weights.map(|x| x * 65535.), [32768., 0., 0., 32767.]);
    }

    fn body(text: &str, hair: Hair, tone: Tone) -> Body {
        Body::fit(&parse(text).unwrap())
            .unwrap()
            .with_appearance(Appearance {
                hair,
                tone,
                ..Appearance::default()
            })
    }

    fn strands(b: &Body) -> Ribbons {
        let parts = super::super::pack::parts().unwrap();
        grow(b, parts, &Growth::new(b)).unwrap().0
    }

    #[test]
    fn the_bob_leaves_room_at_the_nape_without_moving_the_roots() {
        for scale in [0.5, 1., 1.5] {
            let shell = Shell {
                centre: [4., 8., 1700.],
                scale,
                radius: vec![50. * scale; TURNS * RINGS],
            };
            let point = |back: f64, drop: f64| add(shell.centre, mul([0., back, -drop], scale));
            let path = |back, drop| [0., 10., 20., 30., 45.].map(|d| point(back, drop + d));
            let positions = [0., 1., 2., 3., 4.5];
            let mut inside = path(51., 100.);
            ease_nape(&shell, &mut inside, &positions, 10. * scale);
            assert_eq!(inside[0], point(51., 100.));
            assert_eq!(inside[1], point(52., 110.));
            assert_eq!(inside[2], point(53., 120.));
            assert!(inside[3][1] < inside[2][1] && inside[3][1] > inside[1][1]);
            assert_eq!(inside[4], point(51., 145.));
            let mut fine = [point(51., 100.), point(51., 105.), point(51., 120.)];
            ease_nape(&shell, &mut fine, &[0., 0.5, 2.], 10. * scale);
            assert_eq!(fine[2], inside[2]);
            // A wave folds back towards itself. The guide advances
            // 10 mm but its middle rows are less than 1 mm apart.
            for (a, b) in [(51., 51.6), (51.6, 51.)] {
                let mut wave = [
                    point(51., 100.),
                    point(a, 110.),
                    point(b, 110.3),
                    point(51., 130.),
                    point(51., 145.),
                ];
                let old = wave;
                ease_nape(&shell, &mut wave, &positions, 10. * scale);
                assert_eq!(wave[0], old[0]);
                assert_eq!(wave[4], old[4]);
                for (pair, before) in wave.windows(2).zip(old.windows(2)) {
                    let [p, q] = [0, 1].map(|i| dist(pair[i], before[i]));
                    assert!((p - q).abs() <= 0.15 * dist(before[0], before[1]) + 1e-12);
                }
            }
            for mut outside in [path(57., 100.), path(-51., 100.), path(51., 60.)] {
                let original = outside;
                ease_nape(&shell, &mut outside, &positions, 10. * scale);
                assert_eq!(outside, original);
            }
        }
    }

    #[test]
    fn crop_parts_then_returns_to_the_whorl_flow_at_the_temple() {
        let at = |x| crop_sweep([x, -66., 1770.], 0.);
        // Keep the full comb over the opposite brow and the direction
        // change at the part. Let the shorter side settle by the temple.
        assert_eq!(at(-36.), [-1.29, 0.48, 0.44]);
        assert_eq!(at(3.), at(-36.));
        assert!(at(25.)[0] < 0. && at(42.)[0] > 0.);
        assert_eq!(at(48.), [0.; 3]);
        for x in 3..48 {
            let x = f64::from(x);
            let now = at(x);
            let next = at(x + 1.);
            assert!(now[1] > next[1] && now[2] > next[2]);
            assert_eq!(now, crop_sweep([x + 6., -66., 1770.], 1.));
            assert_eq!(now, crop_sweep([x - 6., -66., 1770.], -1.));
        }
        assert_eq!(crop_sweep([0., 9., 1770.], 0.), [0.; 3]);
        assert_eq!(crop_sweep([0., -66., 1713.], 0.), [0.; 3]);
    }

    #[test]
    fn crop_turns_preserve_the_part_and_scale_with_the_head() {
        let make = |scale: f64, z: f64, long: f64, seed| {
            let shell = Shell::new([0.; 3], scale, &[]);
            let start = std::array::from_fn::<_, 5, _>(|i| mul([8. * i as f64, 0., 100.], scale));
            let mut points = start;
            turn_crop(&mut points, &shell, [0., -70., z], long, &Dice::new(seed));
            assert_eq!(points[..2], start[..2]);
            for pair in points.windows(2) {
                assert!((length(sub(pair[1], pair[0])) - 8. * scale).abs() < 1e-10);
            }
            (start, points)
        };
        for (z, long) in [(1730., 32.), (1795., 12.)] {
            let (a, b) = make(1., z, long, 4);
            assert_eq!(a, b);
        }
        let (a, b) = make(1., 1795., 32., 4);
        assert_ne!(b[4], a[4]);
        assert_ne!(b[4], make(1., 1795., 32., 5).1[4]);
        for scale in [0.65, 1., 1.35] {
            let (_, sized) = make(scale, 1795., 32., 4);
            for (p, q) in b.into_iter().zip(sized) {
                assert!(length(sub(mul(p, scale), q)) < 1e-10);
            }
        }
    }

    #[test]
    fn short_hairs_behind_the_ear_keep_their_roots_and_can_diverge_at_the_tip() {
        let back = [0., 90., 1695.];
        assert_eq!(crop_turn(back, 3.), 0.);
        assert_eq!(crop_turn(back, 8.), 1.);
        assert_eq!(crop_turn([78., 10., 1695.], 8.), 0.);
        assert_eq!(crop_turn([0., 70., 1771.], 8.), 0.);
        let make = |scale, seed| {
            let shell = Shell::new([0.; 3], scale, &[]);
            let mut path = [0., 2.5, 5., 7.5].map(|z| mul([0., 90., -z], scale));
            let before = path;
            turn_crop(&mut path, &shell, back, 7.5, &Dice::new(seed));
            assert_eq!(&path[..2], &before[..2]);
            for pair in path.windows(2) {
                assert!((dist(pair[0], pair[1]) - 2.5 * scale).abs() < 1e-10);
            }
            path[3]
        };
        let mut heights = Vec::new();
        for seed in 0..64 {
            let tip = make(1., seed);
            heights.push(tip[1]);
            for scale in [0.65, 1.35] {
                assert!(dist(make(scale, seed), mul(tip, scale)) < 1e-10);
            }
        }
        assert!(heights.iter().any(|&y| y > 90.));
        assert!(heights.iter().any(|&y| y < 90.));
    }

    #[test]
    fn skin_shows_through_the_first_roots_at_both_temples() {
        let skin = [0.55, 0.32, 0.24];
        for style in [
            Hair::Crop,
            Hair::Ponytail,
            Hair::Bob,
            Hair::Coils,
            Hair::None,
        ] {
            let g = Growth::new(&body("34y man 178cm 78kg", style, Tone::Warm));
            for side in [-1., 1.] {
                for angle in [0_f64, 57., 114., 180.] {
                    let a = angle.to_radians();
                    let point = |h| {
                        [
                            side * 76. * a.sin(),
                            CENTRE[1] - 76. * a.cos(),
                            g.margin_height(angle) + h,
                        ]
                    };
                    let under = mix(mul(skin, 0.42), g.colour, 0.6);
                    let full = |p| mix(skin, under, 0.9 * g.cover(p));
                    let p = point(14.);
                    let shade = g.tint(skin, p);
                    if angle == 57. && matches!(style, Hair::Crop | Hair::Ponytail) {
                        let change = dist(skin, shade);
                        assert!(change > 0. && change < dist(skin, full(p)));
                        assert_eq!(g.tint(skin, point(-9.)), skin);
                        assert_eq!(g.tint(skin, point(60.)), full(point(60.)));
                    } else {
                        assert_eq!(shade, full(p));
                    }
                }
            }
        }
    }

    #[test]
    fn crop_thins_across_steep_margins_without_extending_the_hairline() {
        for text in ["34y man 178cm 78kg", "68y man 178cm 78kg", WOMAN] {
            let crop = Growth::new(&body(text, Hair::Crop, Tone::Warm));
            let other = Growth::new(&body(text, Hair::Crop, Tone::Deep));
            for side in [-1., 1.] {
                for az in [57_f64, 114.] {
                    let a = az.to_radians();
                    let point = |h| {
                        [
                            side * 76. * a.sin(),
                            CENTRE[1] - 76. * a.cos(),
                            crop.margin_height(az) + h,
                        ]
                    };
                    let p = point(14.);
                    let d = crop.inside(p);
                    let local = crop.crop_height(p);
                    assert!(local > 0. && local < d);
                    let top = 17. + CROP_FADE_EXTRA_MM * smooth(az, 106., 136.);
                    assert!(crop.faded(p) < smooth(d, -5., top));
                    assert_eq!(crop.faded(p), other.faded(p));
                    assert_eq!(crop.cover(p), other.cover(p));
                    assert_eq!(crop.crop_height(point(-7.)), crop.inside(point(-7.)));
                    assert_eq!(crop.faded(point(-12.)), 0.);
                }
            }
        }
    }

    #[test]
    fn the_crop_fades_longer_at_the_neck_and_keeps_the_same_fine_roots() {
        let crop = Growth::new(&body(WOMAN, Hair::Crop, Tone::Warm));
        let bob = Growth::new(&body(WOMAN, Hair::Bob, Tone::Warm));
        let mut thinner = 0;
        for z in 1585..=1650 {
            let p = [0., 76., f64::from(z)];
            let d = crop.inside(p);
            assert_eq!(crop.fringe_density(p), bob.fringe_density(p));
            assert_eq!(crop.faded(p), smooth(d, -5., 25.));
            assert_eq!(crop.cover(p), crop.faded(p));
            assert!(crop.cover(p) <= bob.cover(p));
            if d > 17. && d < 25. {
                assert!(crop.cover(p) < 1. && bob.cover(p) == 1.);
                thinner += 1;
            }
        }
        assert!(thinner > 0);
        for z in 1740..=1780 {
            let p = [0., -76., f64::from(z)];
            assert_eq!(crop.cover(p), bob.cover(p));
            assert_eq!(crop.faded(p), smooth(crop.inside(p), -5., 17.));
        }
    }

    #[test]
    fn short_coils_continue_the_nape_fade_and_leave_the_forehead_clear() {
        let warm = Growth::new(&body(WOMAN, Hair::Coils, Tone::Warm));
        let grey = Growth::new(&body("68y woman 165cm 60kg", Hair::Coils, Tone::Deep));
        assert_eq!(warm.short_coils([0., -70., 1778.]), 0.);
        assert_eq!(warm.short_coils([0., 80., 1597.]), 0.);
        assert_eq!(warm.short_coils([0., 80., 1668.]), 0.072);
        for x in [-35., 0., 35.] {
            let mut profile = Vec::new();
            for i in 0..280 {
                let p = [x, 76., 1585. + 0.25 * f64::from(i)];
                let short = warm.short_coils(p);
                assert_eq!(short, grey.short_coils(p));
                let d = warm.inside(p);
                if d <= 7. {
                    assert_eq!(short, 0.);
                } else if d >= 23. {
                    assert_eq!(short, 0.072);
                } else {
                    assert!(short > 0. && short < 0.072);
                }
                let total = 0.17 * warm.cover(p) + warm.fringe_density(p) + short;
                profile.push((d, total));
            }
            profile.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert!(
                profile
                    .windows(2)
                    .all(|pair| pair[0].1 <= pair[1].1 + 1e-12)
            );
            assert_eq!(profile.first().unwrap().1, 0.);
            assert_eq!(profile.last().unwrap().1, 0.17 + 0.072);
        }
    }

    #[test]
    fn shorter_coils_grow_between_the_long_curls_and_the_fine_edge() {
        let r = strands(&body(WOMAN, Hair::Coils, Tone::Warm));
        let all = each(&r);
        let long = all.iter().take_while(|s| s.len() == 2 * 24).count();
        let short = all[long..].iter().take_while(|s| s.len() == 2 * 11).count();
        assert!(long > short && short > 0);
        assert_eq!(all[long + short].len(), 2 * 5);
        for strand in &all[long..long + short] {
            let root = middle(strand);
            let end = middle(&strand[strand.len() - 2..]);
            assert!(dist(root, end) < 20.);
        }
    }

    #[test]
    fn nape_fades_across_at_least_fifteen_millimetres() {
        for style in [Hair::Crop, Hair::Bob, Hair::Ponytail, Hair::Coils] {
            let g = Growth::new(&body(WOMAN, style, Tone::Warm));
            // Cross the irregular boundary in the rest chart. Follow a
            // vertical column behind each ear as well as the midline.
            for x in [-35., -17., 0., 17., 35.] {
                let mut fade = Vec::new();
                for i in 0..220 {
                    let z = 1585. + 0.25 * f64::from(i);
                    let p = [x, 76., z];
                    let density = if style == Hair::Crop {
                        g.faded(p)
                    } else {
                        g.cover(p)
                    };
                    if density > 0. && density < 1. {
                        fade.push(z);
                    }
                }
                assert!(!fade.is_empty(), "no nape at {x}, {style:?}");
                let length = fade.last().unwrap() - fade[0];
                assert!(length >= 15., "{style:?} at {x} fades in {length} mm");
            }
        }
    }

    #[test]
    fn fine_hairs_extend_the_nape_without_a_second_density_peak() {
        for (style, plateau) in [
            (Hair::Crop, 1.05),
            (Hair::Bob, 0.21),
            (Hair::Ponytail, 0.27),
            (Hair::Coils, 0.17),
        ] {
            let g = Growth::new(&body(WOMAN, style, Tone::Warm));
            for x in [-35., -17., 0., 17., 35.] {
                let mut profile = Vec::new();
                for i in 0..220 {
                    let z = 1585. + 0.25 * f64::from(i);
                    let p = [x, 76., z];
                    let main = if style == Hair::Crop {
                        g.faded(p)
                    } else {
                        g.cover(p)
                    };
                    let fine = g.fringe_density(p);
                    assert!(fine >= 0.);
                    profile.push((g.inside(p), main, main + fine / plateau));
                }
                // Sort by distance inside the *local* hairline so that
                // measuring across a wavy hairline cannot create a dip.
                profile.sort_by(|a, b| a.0.total_cmp(&b.0));
                assert_eq!(profile.first().unwrap().2, 0.);
                assert_eq!(profile.last().unwrap().2, 1.);
                assert!(profile.iter().any(|&(_, main, all)| main == 0. && all > 0.));
                assert!(
                    profile
                        .windows(2)
                        .all(|pair| pair[0].2 <= pair[1].2 + 1e-12)
                );
                let mut fade = profile.iter().filter(|&&(_, _, all)| all > 0. && all < 1.);
                let begin = fade.next().unwrap().0;
                assert!(fade.next_back().unwrap().0 - begin >= 15.);
            }
        }
    }

    #[test]
    fn fine_hairs_fade_out_at_the_neck_even_in_a_dip_in_the_hairline() {
        let g = Growth::new(&body(WOMAN, Hair::Coils, Tone::Warm));
        let mut dips = 0;
        for y in [65., 76., 85.] {
            for x in -35..=35 {
                let p = [f64::from(x), y, 1585.];
                if g.inside(p) > -12. {
                    dips += 1;
                }
                assert_eq!(g.fringe_density(p), 0., "{p:?}");
                assert_eq!(g.cover(p), 0., "{p:?}");
                assert_eq!(g.fringe_density([p[0], y, 1584.]), 0.);
            }
        }
        assert!(dips > 0);
    }

    #[test]
    fn hair_grows_on_the_scalp_and_nowhere_else() {
        for text in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
            let g = Growth::new(&body(text, Hair::Crop, Tone::Warm));
            for on in [[0., 80., 1780.], [60., 40., 1740.], [-62., 60., 1700.]] {
                assert!(g.cover(on) > 0.95, "{on:?}");
            }
            for off in [
                [0., -80., 1735.],
                [40., -75., 1650.],
                [70., 15., 1670.],
                [0., 78., 1570.],
                [150., 20., 1500.],
            ] {
                assert_eq!(g.cover(off), 0., "{off:?}");
            }
        }
    }

    /// Skin points with their outward normals, filed by cell. This search is separate from
    /// the ear guard's, so that a mistake there cannot hide itself here.
    struct Skin {
        edge: f64,
        cells: HashMap<[i64; 3], Vec<(Point, Point)>>,
    }

    impl Skin {
        /// Keep one skin point in `every`.
        fn new(b: &Body, parts: &[Part], edge: f64, every: usize) -> Self {
            let mut cells: HashMap<[i64; 3], Vec<(Point, Point)>> = HashMap::new();
            for part in parts.iter().filter(|p| is(p, "face")) {
                let at = fitted(b, part);
                for (p, n) in at.iter().zip(normals(&at, &part.faces)).step_by(every) {
                    let key = p.map(|x| (x / edge).floor() as i64);
                    cells.entry(key).or_default().push((*p, n));
                }
            }
            Self { edge, cells }
        }
        /// Height above the nearest skin point within one cell edge, along its normal.
        fn above(&self, p: Point) -> Option<f64> {
            let c = p.map(|x| (x / self.edge).floor() as i64);
            let mut best = (self.edge * self.edge, None);
            for i in 0..27 {
                let key = [c[0] + i % 3 - 1, c[1] + i / 3 % 3 - 1, c[2] + i / 9 - 1];
                for &(q, n) in self.cells.get(&key).into_iter().flatten() {
                    let d = sub(p, q);
                    if dot(d, d) < best.0 {
                        best = (dot(d, d), Some(dot(d, n)));
                    }
                }
            }
            best.1
        }
    }

    /// The edge points of each strand, two to a row, from root to tip.
    fn each(r: &Ribbons) -> Vec<&[Point]> {
        let (mut starts, mut next) = (Vec::new(), u32::MAX);
        for f in r.faces.chunks(6) {
            if f[0] != next {
                starts.push(f[0] as usize);
            }
            next = f[2];
        }
        starts.push(r.at.len());
        starts.windows(2).map(|w| &r.at[w[0]..w[1]]).collect()
    }

    fn middle(row: &[Point]) -> Point {
        mul(add(row[0], row[1]), 0.5)
    }

    #[test]
    fn strands_start_on_the_skin_and_stay_out_of_the_head() {
        let parts = super::super::pack::parts().unwrap();
        let check = |text: &str, hair: Hair| {
            let b = body(text, hair, Tone::Warm);
            // Most hair lies within 4 mm of the skin. Further off, a thinned skin picks out
            // suspects quickly and the whole skin judges them. This samples the stations.
            // A short step can still cross a thin surface between its ends.
            let near = Skin::new(&b, parts, 4., 1);
            let thin = Skin::new(&b, parts, 32., 41);
            let whole = Skin::new(&b, parts, 32., 1);
            let above = |p| {
                near.above(p).or_else(|| match thin.above(p) {
                    Some(h) if h < 0. => whole.above(p),
                    clear => clear,
                })
            };
            // A point 20 mm under the crown must read as inside.
            let skin = near.cells.values().flatten().map(|&(p, _)| p);
            let crown = skin.fold([0., 0., 0.], |a, p| if p[2] > a[2] { p } else { a });
            let planted = above(add(crown, mul(DOWN, 20.)));
            assert!(planted.is_some_and(|h| h < -10.), "{planted:?}");
            let r = strands(&b);
            assert!(r.at.len() > 100_000, "{hair:?}");
            let (weights, extra_weights) = r.weights.as_chunks::<2>();
            let (links, extra_links) = r.joints.as_chunks::<8>();
            assert!(extra_weights.is_empty() && extra_links.is_empty());
            assert_eq!(weights.len(), links.len());
            assert_eq!(weights.len() * 2, r.at.len());
            for (row, joints) in weights.iter().zip(links) {
                assert_eq!(
                    row[0], row[1],
                    "{hair:?} has different weights across a row"
                );
                assert_eq!(
                    &joints[..4],
                    &joints[4..],
                    "{hair:?} has different links across a row"
                );
            }

            // Roots start 0.4 mm under the skin and a ribbon edge reaches half its width
            // beside them, so allow 1 mm.
            let depths = r.at.iter().filter_map(|&p| above(p)).filter(|&h| h < -1.);
            let (inside, deepest) = depths.fold((0, 0.), |(n, d), h| (n + 1, h.min(d)));
            let all = each(&r);
            // Two clear rows can still span a fold of the ear. Check
            // their swept half-widths on the finished strips at bind.
            let face = parts.iter().find(|p| is(p, "face")).unwrap();
            let skin = fitted(&b, face);
            let pinnae = pinna::Pinnae::new(face, &skin);
            for (i, strip) in all.iter().enumerate() {
                for (k, edges) in strip.windows(4).step_by(2).enumerate() {
                    let [a, b, c, d] = [edges[0], edges[1], edges[2], edges[3]];
                    let first = cross(sub(b, a), sub(c, a));
                    let second = cross(sub(b, c), sub(d, c));
                    assert!(
                        dot(first, second) > 0. && dot(sub(b, a), sub(d, c)) > 0.,
                        "{hair:?} strip {i}, segment {k} turns inside out"
                    );
                    let path = [middle(edges), middle(&edges[2..])];
                    let radius = 0.5 * dist(edges[0], edges[1]).max(dist(edges[2], edges[3]));
                    assert!(
                        !pinnae.blocked(path[0], path[1], radius),
                        "{hair:?} strip {i}, segment {k} overlaps the pinna"
                    );
                }
            }
            let max_step = all
                .iter()
                .flat_map(|s| s.windows(4).step_by(2))
                .map(|w| dist(middle(w), middle(&w[2..])))
                .fold(0., f64::max);
            assert!(max_step <= 32., "{hair:?}: longest step {max_step} mm");
            let loose: Vec<Point> = all
                .iter()
                .map(|s| middle(s))
                .filter(|&p| {
                    let height = near.above(p).or_else(|| whole.above(p));
                    height.is_none_or(|h| h.abs() > 1.)
                })
                .collect();
            // Only the tail of a ponytail starts off the skin, and all of it at the band.
            let sum = loose.iter().fold([0.; 3], |a, &p| add(a, p));
            let band = mul(sum, 1. / loose.len().max(1) as f64);
            let tail = hair == Hair::Ponytail;
            let adrift = loose.iter().filter(|&&p| !tail || dist(p, band) > 12.);
            let adrift = adrift.count();
            let thicker = |s: &&&[Point]| {
                let mut rows = s.chunks(2).map(|row| dist(row[0], row[1]));
                let mut last = rows.next().unwrap();
                rows.any(|w| w > std::mem::replace(&mut last, w) + 1e-9)
            };
            let thicker = all.iter().filter(thicker).count();
            let ends =
                |s: &&[Point]| [middle(s), middle(&s[s.len() - 2..])].map(|p| p.map(f64::to_bits));
            let twins = all.len() - all.iter().map(ends).collect::<HashSet<_>>().len();
            (inside + adrift + thicker + twins > 0).then(|| {
                format!(
                    "{hair:?}, {} strands: {inside} points inside, deepest {deepest:.2} mm; \
                     {adrift} roots off the skin; {thicker} thicken; {twins} coincide",
                    all.len()
                )
            })
        };
        let check = &check;
        let faults: Vec<String> = std::thread::scope(|scope| {
            [
                (WOMAN, Hair::Bob),
                (WOMAN, Hair::Ponytail),
                (WOMAN, Hair::Coils),
                ("68y woman 153cm 51kg face 31", Hair::Coils),
                ("82y man 166cm 74kg face 83", Hair::Coils),
                (EXAMPLE_ADULT, Hair::Crop),
                (EXAMPLE_ADULT, Hair::Ponytail),
                (
                    "68y man 5ft 11in 185lb 12% body fat long legs",
                    Hair::Ponytail,
                ),
                (EXAMPLE_CHILD, Hair::Auto),
            ]
            .map(|(text, hair)| scope.spawn(move || check(text, hair)))
            .into_iter()
            .filter_map(|t| t.join().unwrap())
            .collect()
        });
        assert!(faults.is_empty(), "{faults:#?}");
    }

    /// Pose the hair by its chains in the frame of the head and look for points under the skin
    /// of the head. The neck and shoulders move against the head and are left out.
    #[test]
    fn swinging_hair_stays_out_of_the_head() {
        let parts = super::super::pack::parts().unwrap();
        let key = |t: f64, gaze: f64| json!({"time_s":t,"pose":{"angles_deg":{"gaze":gaze}}});
        let keys = [
            key(0., 0.),
            key(0.5, 60.),
            key(1., 60.),
            key(1.8, -60.),
            key(2.4, -60.),
        ];
        let clip: crate::Clip = serde_json::from_value(json!({"keys":keys})).unwrap();
        for (hair, swing) in [(Hair::Bob, 8.), (Hair::Ponytail, 40.)] {
            let b = body(WOMAN, hair, Tone::Warm);
            let samples = clip.sample(&b, 30).unwrap().0;
            let (r, sway) = grow(&b, parts, &Growth::new(&b)).unwrap();
            let near = Skin::new(&b, parts, 4., 1);
            let runs: Vec<_> = sway
                .chains
                .iter()
                .map(|c| sway.run(c, &b, &samples))
                .collect();
            let mut furthest = 0_f64;
            for s in (0..samples.len()).step_by(6) {
                // Where each hair joint has moved to, and how it has turned.
                let mut joints = Vec::new();
                for (chain, run) in sway.chains.iter().zip(&runs) {
                    let mut p = chain.at[0];
                    for (k, &q) in run[s].iter().enumerate() {
                        joints.push((chain.at[k], p, q));
                        p = add(p, crate::math::rot(q, sub(chain.at[k + 1], chain.at[k])));
                    }
                }
                for i in (0..r.at.len()).step_by(5) {
                    let mut at = [0.; 3];
                    for (k, &w) in r.weights[i].iter().enumerate() {
                        let p = match (r.joints[4 * i + k] as usize).checked_sub(JOINTS) {
                            Some(j) => {
                                let (rest, now, q) = joints[j];
                                add(now, crate::math::rot(q, sub(r.at[i], rest)))
                            }
                            None => r.at[i],
                        };
                        at = add(at, mul(p, w));
                    }
                    furthest = furthest.max(dist(at, r.at[i]));
                    if at[2] > sway.levels[0] {
                        let deep = near.above(at).filter(|&h| h < -1.5);
                        assert!(deep.is_none(), "{hair:?} {deep:?} mm at {at:?}");
                    }
                }
            }
            assert!(furthest > swing, "{hair:?} only moved {furthest:.1} mm");
        }
    }

    #[test]
    fn the_same_person_always_gets_the_same_hair() {
        let adult = strands(&body(EXAMPLE_ADULT, Hair::Crop, Tone::Warm));
        let again = strands(&body(EXAMPLE_ADULT, Hair::Crop, Tone::Warm));
        assert!(adult.at == again.at && adult.colour == again.colour);
        // A man's default is the crop and a woman's is the bob.
        assert!(adult.at == strands(&body(EXAMPLE_ADULT, Hair::Auto, Tone::Warm)).at);
        let woman = strands(&body(WOMAN, Hair::Auto, Tone::Warm));
        assert!(woman.at == strands(&body(WOMAN, Hair::Bob, Tone::Warm)).at);
        // Tone changes the colour of every strand and moves none of them.
        let deep = strands(&body(WOMAN, Hair::Auto, Tone::Deep));
        assert!(woman.at == deep.at && woman.faces == deep.faces);
        assert!(woman.colour != deep.colour);
        assert!(adult.at != woman.at);
    }

    #[test]
    fn brow_and_lash_pigment_have_their_own_clocks() {
        let mut dark = 0;
        let mut mixed = 0;
        let mut silver = 0;
        let mut pale_lashes = 0;
        for face in 0_u64..512 {
            let seed = face << 32;
            assert_eq!(orbital_grey(24., seed), (0., 0.));
            let (b, l) = orbital_grey(68., seed);
            let (old_b, old_l) = orbital_grey(83., seed);
            assert!((0. ..=old_b).contains(&b) && old_b <= 1.);
            assert!((0. ..=old_l).contains(&l) && old_l < 0.05);
            dark += i32::from(b == 0.);
            mixed += i32::from(b > 0. && b < 0.5);
            silver += i32::from(b >= 0.5);
            pale_lashes += i32::from(l > 0.);
        }
        assert!(dark > mixed && mixed > silver && silver > 0);
        assert!(pale_lashes > 0 && pale_lashes < mixed);
    }

    #[test]
    fn grey_hairs_mix_within_a_strand() {
        let n = 20_000;
        for (age, spread) in [("38y", 0.03), ("55y", 0.18), ("70y", 0.18)] {
            let g = Growth::new(&body(
                &format!("{age} man 178cm 78kg"),
                Hair::Crop,
                Tone::Light,
            ));
            let mut dice = Dice::new(7);
            let shares: Vec<f64> = (0..n)
                .map(|_| f64::from(count_of(9, g.grey, dice.next())) / 9.)
                .collect();
            let mean = shares.iter().sum::<f64>() / f64::from(n);
            let wide =
                (shares.iter().map(|s| (s - mean).powi(2)).sum::<f64>() / f64::from(n)).sqrt();
            assert!((mean - g.grey).abs() < 0.005, "{age}: {mean} of {}", g.grey);
            assert!(wide < spread, "{age}: strands differ by {wide}");
            // Drawn as single hairs they would differ far more.
            assert!((g.grey * (1. - g.grey)).sqrt() > 2.5 * wide);
        }
        // No strand of a man of 38 stands out in white among light brown ones.
        let g = Growth::new(&body("38y man 178cm 78kg", Hair::Crop, Tone::Light));
        let mut dice = Dice::new(11);
        let brightest = (0..n)
            .map(|_| g.strand(&mut dice, 0.7)[2])
            .fold(0., f64::max);
        let white = linear([178., 174., 167.])[2];
        assert!(brightest < 0.45 * white, "{brightest} of {white}");
        // Hair is grey in the end, and never before its time.
        assert_eq!((count_of(9, 0., 0.999), count_of(9, 1., 0.001)), (0, 9));
    }

    #[test]
    fn a_moving_bare_head_keeps_brows_without_an_empty_scalp() {
        let b = body(WOMAN, Hair::None, Tone::Warm);
        let mut pose = Pose::default();
        pose.express("pucker=1").unwrap();
        let frame = b.pose(&pose).unwrap();
        let glb = b.portrait_glb(&[Sample { time_s: 0., frame }]).unwrap();
        let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let doc: Value = serde_json::from_slice(&glb[20..20 + length]).unwrap();
        let meshes = doc["meshes"].as_array().unwrap();
        assert!(!meshes.iter().any(|m| m["name"] == "hair"));
        let brows = meshes.iter().find(|m| m["name"] == "brows").unwrap();
        assert!(
            !brows["primitives"][0]["targets"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        for a in doc["accessors"].as_array().unwrap() {
            assert!(a["count"].as_u64().unwrap() > 0);
            if let Some(sparse) = a.get("sparse") {
                assert!(sparse["count"].as_u64().unwrap() > 0);
            }
        }
        assert!(
            doc["bufferViews"]
                .as_array()
                .unwrap()
                .iter()
                .all(|v| v["byteLength"].as_u64().unwrap() > 0)
        );
    }

    #[test]
    fn every_style_builds_into_a_portrait() {
        let build = |hair: Hair| {
            let b = body(WOMAN, hair, Tone::Warm);
            let parts = super::super::pack::parts().unwrap();
            let growth = Growth::new(&b);
            let mut data = Buffer::default();
            let drawn = primitive(&b, parts, &growth, None, 5, &mut data).unwrap();
            let (part, _) = drawn.fixed.expect("static brows or scalp");
            assert_eq!(part["material"], 5);
            let frame = b.pose(&Pose::preset("stand").unwrap()).unwrap();
            let glb = b.portrait_glb(&[Sample { time_s: 0., frame }]).unwrap();
            assert_eq!(&glb[..4], b"glTF");
            glb.len()
        };
        let build = &build;
        let sizes = std::thread::scope(|scope| {
            [
                Hair::Crop,
                Hair::Bob,
                Hair::Ponytail,
                Hair::Coils,
                Hair::None,
            ]
            .map(|hair| scope.spawn(move || build(hair)))
            .map(|t| t.join().unwrap())
        });
        // Only brows and lashes remain without scalp hair.
        assert!(sizes[..4].iter().all(|&n| n > sizes[4] + 4_000_000));
        assert!(sizes.iter().all(|&n| n < 60_000_000), "{sizes:?}");
    }
}
