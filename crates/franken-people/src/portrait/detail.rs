//! What the skin below the neck shows between a pore and a hand's breadth: veins, creases, moles,
//! freckles and patches of blood. Everything is placed in the rest frame, in millimetres.
use super::{
    areola::Chest,
    atlas::Mark,
    hair::Growth,
    limbs::{digit, knuckles},
    micro::{grain, patches},
    pigment::{linear, measured, tone},
};
use crate::{
    Adult, Body, Point, Sex, Tone,
    math::{cross, dot, length, mix, mul, sub, unit},
    shape::smooth,
};

/// How strongly a unit of each pigment takes red, green and blue out of the light that comes back.
const BLOOD: Point = [0.10, 0.95, 0.80];
const MELANIN: Point = [0.42, 0.72, 1.05];
/// A vein lies too deep to look red. It takes out the red that would have come back from there.
const VEIN: Point = [0.30, 0.13, 0.05];

/// A line on the skin: points in the two coordinates of its field.
type Path = &'static [[f64; 2]];

/// Veins of the arm by bearing around its axis in degrees and rest height. Bearing 0 faces
/// forward, 90 outward and -90 the body. Each has a half width in millimetres and a prominence.
const ARM: [(Path, f64, f64); 7] = [
    // The cephalic vein climbs from the thumb side to the front of the shoulder.
    (
        &[
            [30., 912.],
            [14., 955.],
            [5., 1010.],
            [9., 1070.],
            [22., 1130.],
            [35., 1185.],
            [44., 1240.],
            [50., 1310.],
        ],
        1.7,
        1.,
    ),
    // The basilic vein starts at the little finger and turns inward around the ulna.
    (
        &[
            [146., 912.],
            [172., 955.],
            [200., 1020.],
            [236., 1095.],
            [276., 1160.],
            [282., 1230.],
            [276., 1300.],
        ],
        1.6,
        0.85,
    ),
    // The link across the hollow of the elbow.
    (&[[21., 1126.], [-18., 1160.], [-70., 1194.]], 1.9, 1.),
    (
        &[
            [-97., 936.],
            [-84., 985.],
            [-60., 1050.],
            [-44., 1110.],
            [-32., 1148.],
        ],
        1.1,
        0.7,
    ),
    (
        &[[88., 925.], [70., 985.], [42., 1050.], [19., 1112.]],
        1.2,
        0.6,
    ),
    (&[[-62., 1040.], [-100., 1085.], [-126., 1130.]], 1., 0.45),
    (
        &[[172., 955.], [128., 1010.], [84., 1048.], [44., 1048.]],
        1.,
        0.4,
    ),
];
/// Veins on the back of the hand, by rest Y and height. They gather between the knuckles.
const HAND: [(Path, f64, f64); 6] = [
    (
        &[[-37., 846.], [-32., 866.], [-21., 884.], [-11., 897.]],
        1.5,
        0.9,
    ),
    (
        &[
            [-15., 844.],
            [-13., 868.],
            [-11., 897.],
            [-20., 913.],
            [-34., 926.],
        ],
        1.6,
        1.,
    ),
    (
        &[[7., 846.], [4., 866.], [-4., 881.], [-11., 897.]],
        1.4,
        0.9,
    ),
    (
        &[[-4., 881.], [6., 899.], [11., 915.], [14., 930.]],
        1.4,
        0.8,
    ),
    (
        &[[-32., 866.], [-39., 884.], [-41., 905.], [-39., 925.]],
        1.3,
        0.7,
    ),
    (&[[4., 866.], [-13., 872.]], 1.1, 0.5),
];
/// Veins on the instep, by distance from the middle of the body and reach forward.
const FOOT: [(Path, f64, f64); 6] = [
    (
        &[
            [72., 112.],
            [90., 125.],
            [110., 122.],
            [128., 108.],
            [139., 86.],
        ],
        1.6,
        1.,
    ),
    (&[[72., 112.], [69., 82.], [70., 52.], [73., 26.]], 1.8, 1.),
    (&[[85., 146.], [89., 125.]], 1.2, 0.7),
    (&[[103., 147.], [107., 122.]], 1.2, 0.7),
    (&[[121., 140.], [124., 111.]], 1.2, 0.7),
    (
        &[[107., 122.], [99., 92.], [88., 62.], [78., 36.]],
        1.3,
        0.7,
    ),
];
/// Veins of the leg, like those of the arm.
const LEG: [(Path, f64, f64); 3] = [
    // The great saphenous vein passes in front of the inner ankle.
    (
        &[
            [-52., 62.],
            [-70., 100.],
            [-86., 180.],
            [-97., 300.],
            [-110., 420.],
            [-120., 500.],
            [-104., 600.],
            [-84., 740.],
        ],
        1.9,
        0.8,
    ),
    (
        &[[128., 60.], [150., 125.], [174., 220.], [180., 330.]],
        1.5,
        0.5,
    ),
    (&[[-86., 180.], [-120., 235.], [-150., 300.]], 1.2, 0.4),
];

/// A bell curve that ends where it no longer shows, because most of the skin lies far from a line.
pub(super) fn bell(a: f64, middle: f64, width: f64) -> f64 {
    let r = (a - middle) / width;
    if r.abs() < 3.2 { (-r * r).exp() } else { 0. }
}

/// Distance to the nearest part of a path. `away` gives the step from here to a point of it.
fn reach(path: Path, away: impl Fn([f64; 2]) -> [f64; 2]) -> f64 {
    let mut best = f64::MAX;
    let mut from = away(path[0]);
    for &q in &path[1..] {
        let to = away(q);
        let d = [to[0] - from[0], to[1] - from[1]];
        let t = -(from[0] * d[0] + from[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]);
        let t = t.clamp(0., 1.);
        best = best.min((from[0] + t * d[0]).hypot(from[1] + t * d[1]));
        from = to;
    }
    best
}

/// Bearing around the axis of a limb and distance from it, for a limb on the left.
fn around([x, y, _]: Point, axis: [f64; 2]) -> [f64; 2] {
    let (out, ahead) = (x - axis[0], axis[1] - y);
    [out.atan2(ahead).to_degrees(), out.hypot(ahead)]
}

/// The middle of a limb at a rest height, from points on its axis.
fn axis(rows: &[[f64; 3]], z: f64) -> [f64; 2] {
    let k = rows.partition_point(|r| r[2] < z).clamp(1, rows.len() - 1);
    let (a, b) = (rows[k - 1], rows[k]);
    let t = ((z - a[2]) / (b[2] - a[2])).clamp(0., 1.);
    [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
}
const ARM_AXIS: [[f64; 3]; 6] = [
    [427., -14., 911.],
    [402., -9., 980.],
    [367., 1., 1068.],
    [332., 8., 1149.],
    [294., 6., 1232.],
    [245., 4., 1345.],
];
const LEG_AXIS: [[f64; 3]; 5] = [
    [101., 5., 76.],
    [98., 15., 306.],
    [96., -11., 501.],
    [94., -4., 703.],
    [91., 4., 940.],
];

/// Full inside a spot of radius `r`, with a border as wide as `soft` on both sides.
pub(super) fn edge(d: f64, r: f64, soft: f64) -> f64 {
    smooth(d, r + soft, r - soft)
}

/// Call `each` with the distance to every spot near a point, and three random numbers for it.
/// One spot lies in each cube of `cell` millimetres.
pub(super) fn spots(p: Point, cell: f64, field: i32, mut each: impl FnMut(f64, [f64; 3])) {
    let q = p.map(|x| x / cell);
    let base = q.map(|x| (x - 0.5).floor() as i32);
    for n in 0..8 {
        let c: [i32; 3] = std::array::from_fn(|k| base[k] + (n >> k & 1));
        let r = seed(c, field);
        // Kept inside its cube, a spot is never missed from the eight nearest.
        let at: Point = std::array::from_fn(|k| f64::from(c[k]) + 0.25 + 0.5 * r(k as i32));
        each(length(sub(at, q)) * cell, [r(3), r(4), r(5)]);
    }
}

fn field_of(field: i32, layer: i32) -> i32 {
    field.wrapping_add(32 * (layer + 1))
}

/// Millimetres of a texel of the face sheet, the median over the skin of the face.
pub(super) const FACE_TEXEL: f64 = 0.12;
/// The same on the sheet of the body. Hands have finer texels than the rest. Where the two sheets meet
/// at the neck both draw the body's furrows as the body's sheet does, so that no seam shows.
pub(super) const BODY_TEXEL: f64 = 0.38;

/// Depth in millimetres of the furrows that part the skin into small fields, at a rest point whose
/// surface faces `out`. Three nets of cells lie over each other, `cell` the middle one. Every boundary
/// between two cells takes a depth of its own, so that many all but vanish and the cells merge into
/// larger, uneven fields: one net of equal grooves reads as the scales of a reptile. Langer's lines run
/// level round the trunk and the limbs. Cells grow long along them and the boundaries that follow them
/// run deeper. A line narrower than a texel of `texel` millimetres widens to it and grows shallower by
/// the same share, so that the sheet keeps its shade without aliasing. The deepest crossing stays under
/// 100 µm, the deepest primary lines of skin (docs/references.md, Relief of the skin).
pub(super) fn furrows(p: Point, out: Point, cell: f64, texel: f64, field: i32) -> f64 {
    let level = cross([0., 0., 1.], out);
    let lean = length(level);
    let along = if lean > 1e-6 {
        mul(level, 1. / lean)
    } else {
        [1., 0., 0.]
    };
    // Skin that faces up or down has no level way round it.
    let stretch = 1. + 0.4 * smooth(lean, 0.2, 0.6);
    let squeeze = stretch.powf(-0.5);
    let mut depth = 0.;
    for (layer, (size, share)) in [(0.61, 0.38), (1., 0.62), (1.7, 0.54)]
        .into_iter()
        .enumerate()
    {
        let size = size * cell;
        let field = field_of(field, 7 + layer as i32);
        let ([first, second], cubes, step) = two_nearest(p, size, field, along, squeeze);
        let g = boundary(cubes, field);
        let keep = 0.08 + 0.92 * g * g;
        // A boundary runs at right angles to the step between its two seeds.
        let across = dot(step, along).abs() / length(step).max(1e-9);
        let lined = (1. + 1.3 * (stretch - 1.) * (1. - 2. * across * across)).max(0.25);
        let gap = second - first;
        // The gap between the two distances grows twice as fast as the step from the boundary.
        let line = |w: f64| {
            let wide = w.hypot(2. * texel);
            w / wide * bell(gap, 0., wide)
        };
        let w = 0.11 * size;
        depth += share * keep * lined * (0.55 * line(0.42 * w) + 0.45 * line(w));
    }
    0.04 * depth
}

/// The two seeds nearest a point, one in each cube of `cell` millimetres and anywhere in it but its
/// rim. Steps along the unit `along` count `squeeze` of their length. Returns both distances, both
/// cubes, and the step from the nearest seed to the next.
fn two_nearest(
    p: Point,
    cell: f64,
    field: i32,
    along: Point,
    squeeze: f64,
) -> ([f64; 2], [[i32; 3]; 2], Point) {
    let base = p.map(|x| (x / cell).floor() as i32);
    let mut best = [(f64::MAX, [0; 3], [0.; 3]); 2];
    for n in 0..27_i32 {
        let c = [
            base[0] + n % 3 - 1,
            base[1] + n / 3 % 3 - 1,
            base[2] + n / 9 - 1,
        ];
        let r = seed(c, field);
        let at: Point =
            std::array::from_fn(|k| (f64::from(c[k]) + 0.08 + 0.84 * r(k as i32)) * cell);
        let v = sub(at, p);
        let d = length(sub(v, mul(along, (1. - squeeze) * dot(v, along))));
        if d < best[0].0 {
            best = [(d, c, at), best[0]];
        } else if d < best[1].0 {
            best[1] = (d, c, at);
        }
    }
    let [(d0, c0, a0), (d1, c1, a1)] = best;
    ([d0, d1], [c0, c1], sub(a1, a0))
}

/// A random number that both cells of a boundary agree on.
fn boundary([a, b]: [[i32; 3]; 2], field: i32) -> f64 {
    let key = |c: [i32; 3]| {
        c[0].wrapping_mul(73_856_093)
            ^ c[1].wrapping_mul(19_349_663)
            ^ c[2].wrapping_mul(83_492_791)
    };
    let (a, b) = (key(a), key(b));
    grain(a.min(b), a.max(b).wrapping_add(field))
}

/// Three random numbers and a place for the spot in one cube of a grid.
fn seed(c: [i32; 3], field: i32) -> impl Fn(i32) -> f64 {
    let x = c[0].wrapping_add(c[2].wrapping_mul(7919));
    let y = c[1].wrapping_add(field.wrapping_mul(15_485_863));
    move |k| grain(x.wrapping_add(104_729 * k), y)
}
/// Call `each` with the step along the skin to every hair or pore within `cell` of a point, and two
/// random numbers for it. They lie anywhere in their cubes, so they form no rows. `share` of them
/// exist. A square of `cell` holds one on average.
pub(super) fn near(
    p: Point,
    out: Point,
    cell: f64,
    field: i32,
    share: f64,
    mut each: impl FnMut(Point, [f64; 2]),
) {
    let q = p.map(|x| x / cell);
    let base = q.map(|x| x.floor() as i32 - 1);
    for n in 0..27 {
        let c = [base[0] + n % 3, base[1] + n / 3 % 3, base[2] + n / 9];
        let r = seed(c, field);
        if r(3) >= share {
            continue;
        }
        let at: Point = std::array::from_fn(|k| f64::from(c[k]) + r(k as i32));
        let step = mul(sub(at, q), cell);
        // Those farther above or below belong to skin that lies elsewhere.
        let off = dot(step, out);
        if off.abs() < 0.5 * cell {
            each(sub(step, mul(out, off)), [r(4), r(5)]);
        }
    }
}

/// How much of a hair covers a point. The root lies at `root`, seen from the point, and the hair
/// runs from there along `way` for `long` millimetres, `bend` of them sideways at its tip.
pub(super) fn strand(root: Point, way: Point, out: Point, long: f64, bend: f64, wide: f64) -> f64 {
    let t = (-dot(root, way) / long).clamp(0., 1.);
    let aside = cross(out, way);
    let at = |k: usize| root[k] + t * long * way[k] + bend * t * t * aside[k];
    let away = length(std::array::from_fn(at));
    // Hairs grow thinner towards the tip.
    smooth(away, wide * (1. - 0.4 * t * t), 0.25 * wide)
}

/// A body hair is usually much narrower than a texel. Spread its
/// cross-section with a unit-area quadratic B-spline. For parallel
/// rows their shares sum to the same width at any sub-texel offset.
fn fibre_sample(distance: f64, pitch: f64, width: f64) -> f64 {
    let x = distance.abs() / pitch;
    let weight = if x < 0.5 {
        0.75 - x * x
    } else {
        0.5 * (1.5 - x).max(0.).powi(2)
    };
    width * weight / pitch
}

/// The hair leaves the root along `way`, then bends `bend` millimetres across the local tangent
/// plane by its tip. A kinked hair also swings from side to side, `amplitude` millimetres each way,
/// `waves` times along its length, starting at `phase`. Project onto its changing tangent, twice or,
/// for a kinked hair, three times. Measuring across the original axis alone thins the more curved tips.
fn body_strand(
    root: Point,
    way: Point,
    out: Point,
    long: f64,
    [bend, amplitude, waves, phase]: [f64; 4],
    pitch: f64,
    width: f64,
) -> f64 {
    let x = -dot(root, way);
    let reach = 1.5 * pitch;
    if x < -reach || x > long + reach {
        return 0.;
    }
    let y = -dot(root, cross(out, way));
    // A kink can carry the hair twice its amplitude to one side of the root.
    let swing = 2. * amplitude;
    if y < bend.min(0.) - swing - reach || y > bend.max(0.) + swing + reach {
        return 0.;
    }
    let turn = std::f64::consts::TAU * waves;
    let across = |t: f64| bend * t * t + amplitude * ((turn * t + phase).sin() - phase.sin());
    let mut t = (x / long).clamp(0., 1.);
    for _ in 0..if amplitude > 0. { 3 } else { 2 } {
        let slope = 2. * t * bend + amplitude * turn * (turn * t + phase).cos();
        let step = long * (x - t * long) + slope * (y - across(t));
        t = (t + step / (long * long + slope * slope)).clamp(0., 1.);
    }
    let distance = (x - long * t).hypot(y - across(t));
    fibre_sample(distance, pitch, width * (1. - 0.79 * t * t))
}

/// How far the border of a spot strays, in millimetres. Two fields at an angle hide the grid that
/// either of them is made on.
pub(super) fn ragged([x, y, z]: Point) -> f64 {
    let turned = [0.8 * x + 0.6 * z, 0.8 * y - 0.6 * x, 0.8 * z - 0.6 * y];
    0.24 * patches(turned, 0.7) + 0.2 * patches([x + 0.5 * z, y, z - 0.5 * x], 1.1)
}

/// The skin of one person.
pub(super) struct Detail {
    /// Which way veins and patches wander.
    shift: Point,
    pub(super) field: i32,
    /// How much of the blood below the pigment shows, and how much a mark stands out from it.
    pub(super) clear: f64,
    contrast: f64,
    pub(super) freckles: f64,
    pub(super) moles: f64,
    /// Height and colour of the veins.
    veins: f64,
    pub(super) age: f64,
    /// Hair on the limbs and the chest of a man.
    hairy: f64,
    chest: f64,
    /// Colour of hairs against the skin, and of the grey ones among them.
    fibre: [Point; 2],
    grey: f64,
    /// The nipples and areolae of an adult.
    nipples: Chest,
    /// How dense pubic hair grows, and how far it climbs towards the navel.
    pubic: f64,
    trail: f64,
    cleft: f64,
}

/// Extra blood near the surface and in veins, extra pigment, and height in millimetres.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Ground {
    pub blood: f64,
    pub deep: f64,
    pub melanin: f64,
    pub height: f64,
}

/// The small transverse folds draped over the four knuckles. Take
/// their positions from the digit rays, in the undeformed hand. The
/// loose skin gathers to either side of the cap and leaves the point
/// of the knuckle relatively smooth. All lengths are in mm.
fn knuckle_skin(p: Point, field: i32, age: f64) -> Ground {
    let [x, y, z] = p;
    let mut skin = Ground::default();
    if x.abs() < 330. || !(805. ..874.).contains(&z) {
        return skin;
    }
    let base = field.wrapping_add(if x > 0. { 341 } else { 585 });
    for (i, [_, across, at]) in knuckles().into_iter().enumerate() {
        let u = y - across;
        let v = z - at;
        if u.abs() > 15. || v.abs() > 27. {
            continue;
        }
        let key = base.wrapping_add(39 * i as i32);
        let pick = |k| grain(k, key);
        let jitter = |t: f64, id| patches([t, 77. * pick(id), pick(id + 1) * 93.], 1.);
        let cap = bell(u, 0., 7.6) * bell(v, 6., 11.3);
        let gate = smooth(u.abs(), 15., 8.) * smooth(v.abs(), 27., 15.);
        skin.blood += 0.27 * gate * cap;
        skin.melanin += (0.05 + 0.07 * pick(0)) * gate * cap;
        for j in 0..6 {
            let a = 2 + 6 * j;
            let centre = 5.9 + (f64::from(j) - 2.5) * 2.26 + 1.8 * (pick(a) - 0.5);
            let tilt = 0.38 * (pick(a + 1) - 0.5);
            let arch = 0.043 * (0.7 + 0.6 * pick(a + 2)) * u * u;
            let ridge = centre - tilt * u - arch * (centre - 6.).signum();
            let d = v - ridge + 0.6 * jitter(u * 0.24, a + 3) + 0.16 * jitter(u * 1.07, a + 4);
            let broken = smooth(jitter(u * 0.31, a + 2), -0.54, 0.22);
            let width = 0.31 + 0.33 * pick(a + 5);
            let strength = gate * broken * (0.56 + 0.76 * age) * (1. - 0.61 * cap);
            let trough = strength * bell(d, 0., width);
            let roll = strength * bell(d, 1.84 * width, 1.51 * width);
            skin.height += 0.097 * roll - 0.239 * trough;
            skin.blood += 0.079 * trough;
            skin.melanin += 0.085 * trough;
        }
    }
    skin
}

/// Blend the outer forearm into the much shorter, finer hairs on
/// the back of the hand. The inner wrist and the fingers have no
/// share below the crease. Vary the transition at either edge.
fn wrist_hair(y: f64, z: f64, side: f64) -> (f64, f64, f64) {
    let wrist = smooth(z, 963., 879.);
    let back = smooth(side, 0.01, 0.6);
    let rise = 0.31 * (y + 17.) + 0.007 * (y + 17.).powi(2);
    let knuckle = smooth(z - rise, 833., 884.);
    let strip = smooth(z, 928., 951.);
    let share = strip + (1. - strip) * back * (1. - 0.81 * wrist) * knuckle;
    (share, 9. - 5.3 * wrist, 1. - 0.43 * wrist)
}

/// How much of a rest point lies in the pubic hair, at `q` on the left, facing `out`. `side` is
/// above zero where the skin faces away from the middle. Its upper border lies about 3 cm above the
/// pubic symphysis, and level in women. `trail` raises it towards the navel.
fn pubic_patch(
    [x, _, z]: Point,
    out: Point,
    side: f64,
    trail: f64,
    wander: &impl Fn(f64, f64) -> f64,
) -> f64 {
    if !(800.0..1115.).contains(&z) || x > 140. || out[1] > 0.35 {
        return 0.;
    }
    // The border wanders, finely and over a few centimetres, so that it reads as no line at all.
    let x = x + 5. * wander(0.06, 910.);
    let z = z + 5. * wander(0.05, 920.) + 7. * wander(0.022, 930.);
    // The rest surface turns under between the thighs at 862 mm. Below the mons the hair runs on down
    // the outer lips or round the root of the penis and thins out under the crotch.
    let top = 952. + trail * 38. * smooth(x, 55., 0.);
    let wide = 16. + 0.62 * (z - 862.).max(0.) + 10. * trail;
    // It thins out over two or three centimetres at the top and the sides.
    let mons =
        smooth(x, wide + 13., wide - 11.) * smooth(z, top + 12., top - 16.) * smooth(z, 826., 858.);
    // Sparse on the inner thighs, close to the fold. Denser, it stands apart from the triangle.
    let thigh = smooth(z, 805., 856.)
        * smooth(z, 870., 860.)
        * smooth(x, 64., 30.)
        * smooth(side, 0.4, -0.3);
    // A narrow line up to the navel.
    let line = trail * bell(x, 0., 11.) * smooth(z, top - 5., top + 5.) * smooth(z, 1108., 1080.);
    (mons.powf(1.4) + 0.15 * thigh + 0.7 * line).min(1.)
}

impl Detail {
    pub(super) fn new(body: &Body) -> Self {
        let r = &body.person().request;
        let face = r.face as i32;
        let own = |k: i32| grain(face, 9001 + k);
        let (clear, contrast) = match body.appearance().tone {
            Tone::Light => (1., 1.),
            Tone::Warm => (0.8, 0.85),
            Tone::Brown => (0.45, 0.6),
            Tone::Deep => (0.25, 0.45),
        };
        let height = r.height_m.unwrap_or(1.7);
        let lean = smooth(r.mass_kg / (height * height), 31., 20.);
        let male = f64::from(u8::from(r.sex == Sex::Male));
        let age = smooth(r.age_years, 30., 80.);
        let grown = male * smooth(r.age_years, 15., 24.);
        let growth = Growth::new(body);
        // Hidden, the chest and groin keep plain skin.
        let shown = f64::from(u8::from(body.appearance().adult == Adult::Shown));
        let skin = measured(tone(body.appearance().tone));
        let against = |c: Point, most: f64| std::array::from_fn(|k| (c[k] / skin[k]).min(most));
        Self {
            hairy: grown * (0.35 + 0.65 * own(6)),
            chest: grown * own(7).powf(1.4),
            fibre: [
                against(mul(growth.colour, 0.5), 0.8),
                against(linear([186., 182., 175.]), 1.15),
            ],
            grey: growth.grey,
            shift: std::array::from_fn(|k| 500. * own(k as i32)),
            field: face,
            clear,
            contrast,
            freckles: clear * (0.12 + 0.88 * own(4).powi(2)),
            moles: 0.25 + 0.75 * own(5),
            veins: (0.3 + 0.7 * lean) * (0.5 + 0.5 * male) + 0.35 * age,
            age,
            nipples: if shown > 0. {
                Chest::new(body, face)
            } else {
                Chest::default()
            },
            pubic: shown * smooth(r.age_years, 13., 18.) * (0.7 + 0.3 * own(8)),
            trail: male * own(9),
            cleft: shown * (1. - male) * smooth(r.age_years, 13., 18.),
        }
    }

    /// What all skin shows, on the head and below it, at a rest point whose surface faces `out`.
    /// `cell` is the breadth of the small fields that fine furrows part it into, `texel` the size of
    /// a texel of the sheet in millimetres, and `bare` is full on palms and soles.
    pub(super) fn ground(&self, p: Point, out: Point, cell: f64, texel: f64, bare: f64) -> Ground {
        let seed = std::array::from_fn(|k| p[k] + self.shift[k]);
        let patch = |k: f64| patches(seed, k);
        // Blood and pigment lie unevenly at every size.
        let mut height = 0.035 * patch(0.33) + 0.022 * patch(0.8);
        height -= (1. - 0.6 * bare) * furrows(seed, out, cell, texel, self.field.wrapping_add(4));
        Ground {
            // Palms are blotched red and white.
            blood: 0.045 * patch(0.075)
                + 0.045 * patch(0.16)
                + 0.04 * patch(0.36)
                + bare * (0.16 * patch(0.13) + 0.13 * patch(0.3) + 0.08 * patch(0.7)),
            deep: 0.,
            melanin: 0.03 * patch(0.05) + 0.03 * patch(0.21) + 0.028 * patch(0.62),
            height,
        }
    }

    /// How skin with this much blood and pigment looks.
    pub(super) fn mark(&self, g: Ground) -> Mark {
        let take = |k: usize| {
            self.clear * (g.blood * BLOOD[k] + g.deep * VEIN[k])
                + self.contrast * g.melanin * MELANIN[k]
        };
        Mark {
            colour: std::array::from_fn(|k| (-take(k)).exp()),
            height: g.height,
            gloss: 1.,
        }
    }

    /// Lay hairs over a mark. `ink` holds how much dark and grey hairs cover.
    pub(super) fn under_hair(&self, mark: Mark, ink: [f64; 2]) -> Mark {
        let colour = mix(mark.colour, self.fibre[0], ink[0]);
        Mark {
            colour: mix(colour, self.fibre[1], ink[1] * (1. - ink[0])),
            ..mark
        }
    }

    /// Whether a hair is grey, from its own random number.
    pub(super) fn grey(&self, r: f64) -> usize {
        usize::from((97. * r).fract() < self.grey)
    }

    /// The skin at a rest point whose surface faces `out`, away from the nipples.
    #[cfg(test)]
    pub(super) fn at(&self, p: Point, out: Point) -> Mark {
        self.marked(p, out, (Ground::default(), 0.))
    }

    /// The same at a point that lies at `own` on the person's own surface, which places the nipples.
    pub(super) fn on(&self, p: Point, out: Point, own: Point) -> Mark {
        self.marked(p, out, self.nipples.at(own, BODY_TEXEL))
    }

    /// `nipple` holds what the nipples add, and how much of the place they cover, where no hair grows.
    fn marked(&self, p: Point, out: Point, (nipple, hairless): (Ground, f64)) -> Mark {
        // Marks of the body fade towards the head, which brings its own.
        let below = smooth(p[2], 1534., 1490.);
        if below == 0. {
            return self.mark(self.ground(p, out, 2.6, BODY_TEXEL, 0.));
        }
        let side = out[0] * p[0].signum();
        let q = [p[0].abs(), p[1], p[2]];
        let [x, y, z] = q;
        let seed = std::array::from_fn(|k| p[k] + self.shift[k]);
        let patch = |k: f64| patches(seed, k);
        let hand = smooth(z, 935., 918.) * smooth(x, 330., 350.);
        let palm = hand * smooth(-side, 0.05, 0.55);
        let sole = smooth(z, 34., 8.) * smooth(-out[2], 0.15, 0.7);
        let bare = palm.max(sole);
        let arm = x > 180. + 0.42 * (1420. - z).max(0.) && z > 890. && z < 1330.;
        let leg = z < 860. && !arm && x < 330.;
        let foot = z < 100. && y < -10.;

        // The fields are finer on the hands, whose texels can show them.
        let ground = if hand > 0. {
            let mut fine = self.ground(p, out, 1.3, 0.5 * BODY_TEXEL, bare);
            if hand < 1. {
                // Only furrow height changes scale at the wrist. A
                // step here would print a line in the normal map.
                let coarse = self.ground(p, out, 2.6, BODY_TEXEL, bare);
                fine.height = coarse.height + hand * (fine.height - coarse.height);
            }
            fine
        } else {
            self.ground(p, out, 2.6, BODY_TEXEL, bare)
        };
        let (mut blood, mut deep, mut melanin, mut height) = (0., 0., 0., 0.);

        // Veins. Small shifts make them wander, and each person's differ. They bend in long, smooth
        // curves: a shift of 1.6 mm every centimetre or so drew them as lightning.
        let wander = |k: f64, at: f64| patches([seed[0] + at, seed[1], seed[2] - at], k);
        let bend = [
            5.5 * wander(0.028, 40.) + 0.5 * wander(0.09, 11.),
            6. * wander(0.026, 170.) + 0.5 * wander(0.085, 23.),
        ];
        let mut vein = |d: f64, width: f64, size: f64| {
            // They dip and surface along their way.
            let shown = size * smooth(wander(0.021, 90.) + 0.35 * size, -0.75, 0.35);
            height += 0.62 * self.veins * shown * bell(d, 0., 1.15 * width);
            deep += 0.8 * shown * bell(d, 0., 1.75 * width);
        };
        if arm {
            let [turn, r] = around(q, axis(&ARM_AXIS, z));
            let mm = r.to_radians();
            for (path, width, size) in ARM {
                let base = path[0][0];
                // Turn the bearing so that it runs on from the start of the path.
                let near = turn + 360. * ((base + 60. - turn) / 360.).round();
                let d = reach(path, |[a, h]| [(a - near) * mm + bend[0], h - z + bend[1]]);
                vein(
                    d,
                    width,
                    size * smooth(z, 1310., 1240.).max(0.4) * smooth(z, 890., 925.),
                );
            }
        }
        let back = hand * smooth(side, 0.15, 0.6);
        if back > 0. {
            for (path, width, size) in HAND {
                let d = reach(path, |[a, h]| {
                    [a - y + 0.6 * bend[0], h - z + 0.6 * bend[1]]
                });
                vein(d, width, size * back);
            }
        }
        if foot {
            let top = smooth(out[2].max(-side), 0.15, 0.55);
            for (path, width, size) in FOOT {
                let d = reach(path, |[a, h]| {
                    [a - x + 0.6 * bend[0], h + y + 0.6 * bend[1]]
                });
                vein(d, width, size * top);
            }
        } else if leg {
            let [turn, r] = around(q, axis(&LEG_AXIS, z));
            let mm = r.to_radians();
            for (path, width, size) in LEG {
                let near = turn + 360. * ((path[0][0] - turn) / 360.).round();
                let d = reach(path, |[a, h]| [(a - near) * mm + bend[0], h - z + bend[1]]);
                vein(d, width, size * smooth(z, 760., 260.).max(0.25));
            }
        }
        // A net of thin veins shows through where skin is thin and pale.
        let thin = if arm {
            smooth(-side, -0.2, 0.7)
        } else {
            0.35 + 0.4 * f64::from(u8::from(leg))
        };
        let thin = thin + (0.35 - thin) * hand;
        if back > 0. {
            let cap = knuckle_skin(p, self.field, self.age);
            height += back * cap.height;
            blood += back * cap.blood;
            melanin += back * cap.melanin;
        }
        let net = bell(wander(0.024, 260.), 0., 0.035) + 0.6 * bell(wander(0.043, 310.), 0., 0.04);
        deep += 0.32 * thin * (1. - bare) * net * smooth(wander(0.012, 400.), -0.2, 0.4);

        // Creases are narrow, and blood shows in them.
        let mut crease = 0.;
        let mut cut = |d: f64, width: f64, depth: f64| {
            let c = depth * bell(d, 0., width);
            height -= 0.42 * c;
            crease += c;
        };
        if palm > 0. {
            let u = y + 17.;
            let v = z - 880.;
            let jag = 0.9 * wander(0.13, 60.);
            cut(
                z - (865. - 0.17 * u + 0.003 * u * u) + jag,
                0.55,
                palm * bell(u, 9., 24.),
            );
            cut(
                u + 5. + 0.22 * v + 0.009 * v * v + jag,
                0.6,
                palm * bell(v, 5., 19.),
            );
            cut(
                z - (857. - 0.05 * u - 0.006 * (u - 6.).powi(2)) - jag,
                0.5,
                0.8 * palm * bell(u, 4., 19.),
            );
            cut(
                z - (876. - 0.31 * u) + 1.4 * jag,
                0.4,
                0.4 * palm * bell(u, 12., 11.),
            );
            // Short secondary branches part from the principal folds.
            // Unlike a regular grid, they stop or fork before the edge.
            let faint = palm * (0.76 + 0.36 * self.age);
            for (k, a, b) in [(0.16, 1., 0.35), (0.21, -0.45, 1.), (0.19, 0.8, -0.8)] {
                let t = (b * y - a * z) * k;
                let s = k * (a * y + b * z) + 0.63 * wander(0.091, 500. * k);
                let i = s.round() as i32;
                let dy = s - f64::from(i);
                let bank = self.field.wrapping_add((k * 500.) as i32);
                let off = 0.35 * (grain(i, bank) - 0.5);
                let along = t + 41. * grain(i, bank.wrapping_add(1));
                let gate = smooth(patches([along * 0.53, f64::from(i), off], 1.), -0.32, 0.46);
                let d = (dy - off) / k;
                cut(d, 0.34, 0.29 * faint * gate);
                let fork =
                    smooth(dy.abs(), 0.49, 0.32) * smooth(wander(0.13, 611. * k), -0.1, 0.56);
                cut(
                    d - 1.1 * wander(0.09, 430. * k),
                    0.26,
                    0.17 * faint * gate * fork,
                );
            }
        }
        if arm {
            let [turn, r] = around(q, axis(&ARM_AXIS, z));
            let mm = r.to_radians();
            let inside = bell(turn, -92., 62.);
            let jag = 0.8 * wander(0.08, 60.);
            for (h, size) in [(926.5, 1.), (933., 0.75), (941., 0.35)] {
                cut(
                    z - h - 0.0011 * ((turn + 92.) * mm).powi(2) + jag,
                    0.45,
                    size * inside,
                );
            }
            // The creases in front of a straight elbow are shallow folds. As deep and narrow as
            // those of the wrist, and red with the blood in them, they read as scratches.
            let front = bell(turn, -18., 48.);
            for (h, size) in [(1170., 0.4), (1178., 0.22), (1163., 0.15)] {
                cut(
                    z - h + 0.12 * (turn + 18.) * mm + 2. * jag,
                    1.1,
                    size * front,
                );
            }
            // Loose skin gathers over the point of a straight elbow.
            let behind = (turn.abs() - 180.).abs();
            let ring = (behind * mm).hypot(1.25 * (z - 1160.));
            let folds = bell(ring, 0., 24.) * smooth(out[1], 0.2, 0.7);
            let s = 0.24 * (z + 2.6 * wander(0.07, 30.)) + 0.5 * wander(0.19, 80.);
            cut((s - s.round()).abs() / 0.24, 0.55, 0.75 * folds);
        }
        if leg {
            let hollow = smooth(out[1], 0.3, 0.8) * bell(x, 97., 38.);
            let jag = 1.6 * wander(0.05, 60.);
            for (h, size) in [(507., 0.55), (490., 0.35)] {
                cut(z - h + jag, 0.7, size * hollow);
            }
            let knee = bell(z, 520., 22.) * bell(x, 98., 30.) * smooth(-out[1], 0.3, 0.8);
            let s = 0.16 * (z + 0.006 * (x - 98.).powi(2) + 2. * jag);
            cut((s - s.round()).abs() / 0.16, 0.8, 0.4 * knee);
        }
        let place = digit(p).map(|d| d.folds());
        if let Some((_, volar, _)) = &place {
            let jag = 0.35 * wander(0.35, 60.);
            for (f, width, size) in volar {
                cut(f + jag, *width, *size);
            }
        }
        // Rings around the neck deepen with age.
        let throat = smooth(-out[1], -0.1, 0.6) * bell(x, 0., 70.);
        for (h, size) in [(1513., 0.55), (1494., 0.4)] {
            let d = z - h - 0.004 * x * x + 1.5 * wander(0.05, 60.);
            cut(d, 0.8, (0.25 + 0.75 * self.age) * size * throat);
        }
        if let Some((dorsal, _, scale)) = place {
            for (k, (f, width, size)) in dorsal.into_iter().enumerate() {
                // No two folds run the same way, and none runs all the way across.
                let own = 41. * k as f64;
                let broken = smooth(wander(0.24, own), -0.7, 0.15);
                let f = f + 0.6 * wander(0.35, 60.) + 0.55 * wander(0.16, own);
                let c = scale * size * broken * bell(f, 0., width);
                height -= 0.36 * c;
                crease += 0.35 * c;
            }
        }
        blood += 0.26 * crease * (0.5 + 0.5 * self.clear);
        melanin += 0.1 * crease;

        // Sun reaches the shoulders, the outer forearm, the shin and the back of the hand.
        let forearm = f64::from(u8::from(arm))
            * smooth(z, 1200., 1100.)
            * smooth(side, -0.6, 0.5)
            * (1. - hand);
        let shoulder = smooth(z, 1330., 1440.) * smooth(out[2] + 0.5 * out[1], -0.2, 0.6);
        let sun = (0.18 + 0.8 * forearm + 0.9 * shoulder + 0.7 * back).min(1.) * (1. - bare);
        let ragged = ragged(seed);
        let drift = smooth(patch(0.03), -0.6, 0.6);
        spots(p, 5., self.field, |d, r| {
            if r[0] < 0.75 * self.freckles * sun * (0.4 + drift) {
                melanin += (0.12 + 0.3 * r[1]) * edge(d + ragged, 0.5 + 0.9 * r[2], 0.45);
            }
        });
        if self.age > 0.1 {
            spots(p, 17., self.field.wrapping_add(1), |d, r| {
                if r[0] < 0.6 * self.age * sun {
                    let wide = 1.4 + 2.8 * r[2] * r[2];
                    melanin += (0.2 + 0.3 * r[1]) * edge(d + 1.6 * ragged, wide, 0.5);
                }
            });
            spots(p, 26., self.field.wrapping_add(2), |d, r| {
                if r[0] < 0.5 * self.age && !arm && !leg {
                    blood += 1.3 * edge(d, 0.5 + 0.5 * r[2], 0.25);
                }
            });
        }
        spots(p, 36., self.field.wrapping_add(3), |d, r| {
            if r[0] < 0.55 * self.moles * (1. - bare) {
                let wide = 0.7 + 1.5 * r[1] * r[1];
                let spot = edge(d + 0.4 * ragged, wide, 0.35);
                melanin += (0.75 + 0.7 * r[2]) * spot;
                height += 0.35 * smooth(r[2], 0.55, 0.9) * spot;
            }
        });

        // Hair grows thickest on the outer forearm and the shin. It points down the limb, and on
        // the chest and belly towards the middle.
        let mut ink = [0.; 2];
        let mut cover = 1.;
        let (share, way, long) = if arm || (hand > 0. && z > 828.) {
            let [turn, _] = around(q, axis(&ARM_AXIS, z));
            let outer = 1. - 0.9 * bell(turn, -92., 75.);
            let along = 0.14 + 0.86 * smooth(z, 1215., 1130.);
            let (density, length, weight) = wrist_hair(y, z, side);
            cover = weight;
            (outer * along * density, [0.25, 0.55, -1.], length)
        } else if leg {
            let shin = smooth(z, 82., 125.) * smooth(z, 480., 430.);
            let thigh = 0.5 * smooth(z, 545., 600.) * smooth(z, 830., 760.);
            let inner = 1. - 0.7 * smooth(-side, 0.2, 0.9);
            ((shin + thigh) * inner, [0.15, 0.35, -1.], 10.)
        } else if out[1] < 0. && z > 900. {
            let chest = bell(x, 45., 52.) * bell(z, 1335., 52.);
            let line = 0.8 * bell(x, 0., 13.) * smooth(z, 1040., 1080.) * smooth(z, 1260., 1200.);
            (
                (chest + line) * self.chest * smooth(-out[1], 0., 0.5),
                [-0.9, 0., -0.7],
                10.,
            )
        } else {
            (0., [0., 0., -1.], 1.)
        };
        let share = share * self.hairy * (1. - bare) * (1. - hairless);
        // `cell` holds one root in each of its cubes and layers, and `curl` bends the hairs more.
        let pitch = BODY_TEXEL * (1. - 0.5 * hand);
        let mut draw = |share: f64,
                        way: Point,
                        long: f64,
                        (cell, layers): (f64, i32),
                        (curl, [kink, wavelength]): (f64, [f64; 2]),
                        cover: f64| {
            if share <= 0.02 {
                return;
            }
            let turn = wander(0.03, 700.) * (1. - 0.68 * hand);
            let way = [
                p[0].signum() * (way[0] + 0.5 * turn),
                way[1] + 0.4 * turn,
                way[2],
            ];
            let way = unit(sub(way, mul(out, dot(way, out))));
            let aside = cross(out, way);
            for layer in 0..layers {
                near(
                    p,
                    out,
                    cell,
                    field_of(self.field, layer),
                    share,
                    |root, r| {
                        // No two hairs run quite the same way.
                        let lean = 0.9 * ((13. * r[1]).fract() - 0.5);
                        let way = unit(std::array::from_fn(|k| way[k] + lean * aside[k]));
                        let long = long * (0.45 + 0.55 * r[0]);
                        let bend = curl * (5. - 3.7 * hand) * ((41. * r[1]).fract() - 0.5);
                        let width = cover * (0.056 + 0.055 * r[0]);
                        // A kinked hair waves at a length and from a start of its own.
                        let waves = if wavelength > 0. {
                            long / (wavelength * (0.7 + 0.6 * (53. * r[0]).fract()))
                        } else {
                            0.
                        };
                        let phase = std::f64::consts::TAU * (29. * r[0]).fract();
                        // And swings by its own amount. All at full swing, every hair drew the
                        // same Z.
                        let kink = kink * (0.45 + 0.8 * (67. * r[1]).fract());
                        let curve = [bend, kink, waves, phase];
                        let shown = body_strand(root, way, out, long, curve, pitch, width);
                        let kind = self.grey(r[1]);
                        // The next fibre covers a share of the skin still visible.
                        ink[kind] += (1. - ink[kind]) * shown;
                    },
                );
            }
        };
        draw(share, way, long, (10., 8), (1., [0., 0.]), cover);
        // Adults of both sexes grow coarse, curled hair over the mons pubis, in a triangle whose
        // sides follow the folds of the groin. It spreads onto the inner thighs, and in many men up
        // towards the navel. Each hair kinks from side to side, 1.1 to 3 mm each way about every
        // 8 mm, and fewer, coarser hairs leave skin showing between them: combed straight they read
        // as fur.
        let pubic = self.pubic * (1. - hairless) * pubic_patch(q, out, side, self.trail, &wander);
        draw(pubic, [-0.35, 0., -1.], 13., (6., 9), (2.5, [2.4, 8.]), 2.);
        melanin += 0.14 * pubic.min(1.);
        // In women the cleft between the labia shows below the mons.
        let cleft = self.cleft * bell(x, 0., 1.5) * smooth(z, 892., 878.) * smooth(z, 838., 850.);
        height -= 1.2 * cleft;
        melanin += 0.3 * cleft;
        let mark = self.mark(Ground {
            blood: ground.blood + below * blood + nipple.blood,
            deep: below * deep,
            melanin: ground.melanin + below * melanin + nipple.melanin,
            height: ground.height + below * height + nipple.height,
        });
        self.under_hair(mark, ink.map(|i| below * i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Appearance, math::normals, parse};

    fn person(who: &str, tone: Tone) -> Detail {
        let body = Body::fit(&parse(who).unwrap()).unwrap();
        Detail::new(&body.with_appearance(Appearance {
            tone,
            ..Appearance::default()
        }))
    }

    /// Every seventh point of the rest surface below the head, in millimetres, and its normal.
    fn skin() -> Vec<(Point, Point)> {
        let basis = crate::basis::Basis::get().unwrap();
        let points: Vec<_> = basis.points.iter().map(|&p| mul(p, 1000.)).collect();
        let out = normals(&points, &basis.faces);
        points
            .into_iter()
            .zip(out)
            .filter(|(p, _)| p[2] < 1540.)
            .step_by(7)
            .collect()
    }

    #[test]
    fn dorsal_folds_follow_the_digit_rays_and_vary_between_hands() {
        for [x, y, z] in knuckles() {
            let mut d = [0.; 4];
            for i in -20..=20 {
                for j in -18..=18 {
                    let p = [x, y + 0.4 * f64::from(i), z + 5. + 0.35 * f64::from(j)];
                    let a = knuckle_skin(p, 714, 0.);
                    let old = knuckle_skin(p, 714, 1.);
                    let other = knuckle_skin([-p[0], p[1], p[2]], 714, 0.);
                    let seed = knuckle_skin(p, i32::MAX, 0.);
                    assert_eq!(a.height, knuckle_skin(p, 714, 0.).height);
                    assert!(old.height.is_finite() && old.height.abs() < 1.5);
                    d[0] += a.height.abs();
                    d[1] += old.height.abs();
                    d[2] += (a.height - other.height).abs();
                    d[3] += (a.height - seed.height).abs();
                }
            }
            assert!(d[1] > d[0] && d[0] > 0. && d[2] > 0. && d[3] > 0., "{d:?}");
        }
        for p in [[450., -16., 767.], [130., -16., 837.], [423., -17., 930.]] {
            let m = knuckle_skin(p, i32::MAX, 1.);
            assert_eq!([m.height, m.blood, m.melanin], [0.; 3]);
        }
    }

    #[test]
    fn wrist_hair_fades_on_the_back_and_stops_on_the_palm() {
        for y in [-46., -12., 14.] {
            let mut last = (0., 0., 0.);
            for z in 818..=968 {
                let now = wrist_hair(y, f64::from(z), 0.9);
                assert!(now.0 >= last.0 && now.1 >= last.1 && now.2 >= last.2);
                assert!((0. ..=1.).contains(&now.0));
                if z > 818 {
                    assert!(now.0 - last.0 < 0.07);
                }
                if z <= 828 {
                    assert_eq!(now.0, 0.);
                }
                if z <= 928 {
                    assert_eq!(wrist_hair(y, f64::from(z), -0.91).0, 0.);
                }
                last = now;
            }
            assert_eq!(last, (1., 9., 1.));
            let (weight, span, dye) = wrist_hair(y, 875., 1.);
            assert!(weight > 0. && weight < 0.3 && span < 4. && dye < 0.65);
        }
    }

    #[test]
    fn veins_stand_out_and_look_blue_most_in_fair_skin() {
        // Along the back of the hand, across the veins that gather there.
        let row = |tone| {
            let detail = person("40y man 180cm 72kg face 3", tone);
            let across =
                (0..500).map(|i| detail.at([452., -38. + 0.1 * f64::from(i), 868.], [1., 0., 0.]));
            let row: Vec<_> = across.collect();
            let rank = |m: &Mark| (m.height * 1e6) as i64;
            let top = *row.iter().max_by_key(|m| rank(m)).unwrap();
            let low = *row.iter().min_by_key(|m| rank(m)).unwrap();
            (
                top.height - low.height,
                (top.colour[2] / top.colour[0]) / (low.colour[2] / low.colour[0]),
            )
        };
        let (fair, deep) = (row(Tone::Light), row(Tone::Deep));
        assert!(fair.0 > 0.25 && fair.0 < 1.2, "{fair:?}");
        assert!((fair.0 - deep.0).abs() < 1e-9);
        assert!(
            fair.1 > 1.05 && deep.1 > 1. && deep.1 < 0.5 + 0.5 * fair.1,
            "{fair:?} {deep:?}"
        );
    }

    #[test]
    fn furrows_differ_from_boundary_to_boundary_and_run_level_round_the_body() {
        // Skin that faces out to the side, walked 200 mm up and 200 mm round.
        let out = [1., 0., 0.];
        let walk = |step: Point| -> Vec<f64> {
            let at = |i: i32| mul(step, 0.005 * f64::from(i));
            (0..40_000)
                .map(|i| furrows(at(i), out, 2.6, 0.02, 7))
                .collect()
        };
        let (up, round) = (walk([0., 0., 1.]), walk([0., 1., 0.]));
        let sum = |d: &[f64]| d.iter().sum::<f64>();
        // Light sees how fast the height changes. A walk up climbs in and out of every level
        // boundary, and those run deeper; it slides along them on a walk round. The sum of the depth
        // itself would not tell: a walk crosses a line at a slant less often but for longer.
        let change = |d: &[f64]| d.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>();
        assert!(
            change(&up) > 1.2 * change(&round),
            "{} {}",
            change(&up),
            change(&round)
        );
        // The deepest point of each crossing. One net of equal grooves, which reads as the
        // scales of a reptile, gives nearly the same depth at every one.
        let tops: Vec<f64> = up
            .windows(3)
            .filter(|w| w[1] > w[0] && w[1] >= w[2] && w[1] > 1e-4)
            .map(|w| w[1])
            .collect();
        let mean = sum(&tops) / tops.len() as f64;
        let spread =
            (tops.iter().map(|t| (t - mean).powi(2)).sum::<f64>() / tops.len() as f64).sqrt();
        assert!(
            tops.len() > 100 && spread > 0.4 * mean,
            "{} {mean} {spread}",
            tops.len()
        );
        assert!(up.iter().chain(&round).all(|d| (0. ..0.1).contains(d)));
    }

    #[test]
    fn marks_stay_within_what_the_sheet_can_hold() {
        let even = super::super::pigment::linear([super::super::atlas::EVEN; 3])[0];
        for (who, tone) in [
            ("80y woman 160cm 60kg face 2", Tone::Light),
            ("25y man 185cm 85kg face 8", Tone::Deep),
        ] {
            let detail = person(who, tone);
            let skin = skin();
            let mut lost = 0;
            let mut mean = [0.; 3];
            for (p, out) in &skin {
                let m = detail.at(*p, *out);
                assert!(
                    m.colour.iter().all(|c| *c > 0.02 && c.is_finite()),
                    "{p:?} {m:?}"
                );
                assert!(m.height.abs() < 1.5, "{p:?} {m:?}");
                lost += usize::from(m.colour.iter().any(|c| c * even > 1.));
                mean = std::array::from_fn(|k| mean[k] + m.colour[k] / skin.len() as f64);
            }
            assert!(lost * 100 < skin.len(), "{who} {lost} of {}", skin.len());
            // The colour of the whole person comes from the tone, not from here.
            assert!(
                mean.iter().all(|c| (0.9..1.03).contains(c)),
                "{who} {mean:?}"
            );
        }
    }

    #[test]
    fn body_hair_keeps_its_width_as_it_crosses_texel_rows() {
        for pitch in [BODY_TEXEL, 0.5 * BODY_TEXEL] {
            for width in [0.041, 0.087, 0.11] {
                for i in 0..=64 {
                    let offset = f64::from(i) / 64.;
                    let area = (-2..=3)
                        .map(|j| {
                            fibre_sample((f64::from(j) - offset) * pitch, pitch, width) * pitch
                        })
                        .sum::<f64>();
                    assert!(
                        (area - width).abs() < 1e-12,
                        "{pitch} {width} {offset} {area}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_curved_hair_tapers_and_ends_in_both_skin_charts() {
        for pitch in [BODY_TEXEL, 0.5 * BODY_TEXEL] {
            let mark = |x, y, bend| {
                body_strand(
                    [x, y, 0.],
                    [1., 0., 0.],
                    [0., 0., 1.],
                    8.,
                    [bend, 0., 0., 0.],
                    pitch,
                    0.085,
                )
            };
            for bend in [-2., 0., 2.] {
                let mut prior = 1.;
                for i in 0..=32 {
                    let t = f64::from(i) / 32.;
                    let c = mark(-8. * t, -bend * t * t, bend);
                    let expected = 0.75 * 0.085 * (1. - 0.79 * t * t) / pitch;
                    assert!(c > 0. && c < prior && (c - expected).abs() < 1e-12);
                    prior = c;
                }
                assert_eq!(mark(2. * pitch, 0., bend), 0.);
                assert_eq!(mark(-8. - 2. * pitch, -bend, bend), 0.);
                assert_eq!(mark(-4., bend.signum() * 4., bend), 0.);
            }
        }
    }

    #[test]
    fn adults_grow_pubic_hair_and_children_none() {
        // Every point of the rest surface over the mons, not every seventh, and its normal.
        let basis = crate::basis::Basis::get().unwrap();
        let points: Vec<_> = basis.points.iter().map(|&p| mul(p, 1000.)).collect();
        let out = normals(&points, &basis.faces);
        let mons: Vec<_> = points
            .into_iter()
            .zip(out)
            .filter(|(p, out)| p[0].abs() < 30. && (905.0..940.).contains(&p[2]) && out[1] < -0.5)
            .collect();
        assert!(mons.len() > 20, "{}", mons.len());
        let light = |d: &Detail| {
            let sum: f64 = mons.iter().map(|(p, out)| d.at(*p, *out).colour[1]).sum();
            sum / mons.len() as f64
        };
        for who in [
            "30y woman 165cm 60kg",
            "30y man 178cm 78kg",
            "60y woman 160cm 70kg",
        ] {
            let mut d = person(who, Tone::Light);
            let with = light(&d);
            d.pubic = 0.;
            assert!(with < 0.95 * light(&d), "{who} {with}");
        }
        for who in ["10y girl 140cm 33kg", "8y boy 128cm 26kg"] {
            assert_eq!(person(who, Tone::Light).pubic, 0., "{who}");
        }
    }

    #[test]
    fn hidden_adults_keep_plain_skin_on_the_chest_and_groin() {
        for who in ["30y woman 165cm 60kg", "30y man 178cm 78kg"] {
            let body = Body::fit(&parse(who).unwrap()).unwrap();
            let style = |adult| Appearance {
                adult,
                ..Appearance::default()
            };
            let shown = Detail::new(&body.clone().with_appearance(style(Adult::Shown)));
            let hidden = Detail::new(&body.with_appearance(style(Adult::Hidden)));
            assert_eq!(shown.nipples.count(), 2, "{who}");
            assert!(shown.pubic > 0., "{who}");
            assert_eq!(hidden.nipples.count(), 0, "{who}");
            assert_eq!((hidden.pubic, hidden.cleft), (0., 0.), "{who}");
            // The rest of the skin and its hair stay as they were.
            let rest = |d: &Detail| [d.hairy, d.chest, d.freckles, d.moles, d.veins, d.trail];
            assert_eq!(rest(&hidden), rest(&shown), "{who}");
        }
    }

    #[test]
    fn men_grow_hair_on_their_shins_and_nobody_on_the_soles() {
        // Share of points that a hair darkens, against the same skin of a woman.
        let hairs = |who: &str, low: f64, high: f64| {
            let (one, bald) = (person(who, Tone::Warm), person(who, Tone::Warm));
            let bald = Detail { hairy: 0., ..bald };
            let at = |i: i32| {
                [
                    98. + 0.3 * f64::from(i % 60),
                    -45.,
                    low + 0.37 * f64::from(i),
                ]
            };
            let all: Vec<_> = (0..2000).map(at).filter(|p| p[2] < high).collect();
            let out = if low < 20. {
                [0., 0., -1.]
            } else {
                [0., -1., 0.]
            };
            let dark = |p: &&Point| one.at(**p, out).colour[1] < 0.93 * bald.at(**p, out).colour[1];
            all.iter().filter(dark).count() as f64 / all.len() as f64
        };
        let man = hairs("35y man 180cm 80kg face 3", 150., 400.);
        assert!((0.02..0.3).contains(&man), "{man}");
        assert_eq!(hairs("35y woman 170cm 65kg face 3", 150., 400.), 0.);
        assert_eq!(hairs("14y boy 160cm 50kg face 3", 150., 400.), 0.);
        assert_eq!(hairs("35y man 180cm 80kg face 3", 0., 20.), 0.);
    }

    /// Every number names a face, however large.
    #[test]
    fn the_largest_face_number_is_a_person_too() {
        let detail = person("40y man 180cm 72kg face 4294967295", Tone::Warm);
        for (p, out) in skin().iter().step_by(23) {
            assert!(detail.at(*p, *out).height.is_finite());
        }
    }

    #[test]
    fn a_face_number_brings_its_own_marks() {
        let looks = |who| {
            let detail = person(who, Tone::Warm);
            let list: Vec<_> = skin()
                .iter()
                .step_by(9)
                .map(|(p, out)| detail.at(*p, *out).colour)
                .collect();
            list
        };
        let one = looks("35y man 180cm 80kg face 3");
        assert_eq!(one, looks("35y man 180cm 80kg face 3"));
        let other = looks("35y man 180cm 80kg face 4");
        let differ = one.iter().zip(&other).filter(|(a, b)| a != b).count();
        assert!(differ * 10 > 9 * one.len(), "{differ} of {}", one.len());
    }
}
