//! Lids that travel over the globe. The margins and the front of the eye are the same functions
//! that build the resting lids in tools/sculpt/ocular.py.
//!
//! In each upright section the lids are a graph of depth over height. A strictly rising map of
//! the heights therefore keeps them free of folds and crossings, even when they are shut.
use super::{Kind, skin::Field};
use crate::{
    Point,
    face::{CORNEAL_RISE, GLOBE_RADIUS},
    shape::{bump, smooth},
};

/// Pivot of the left eye.
pub(super) const EYE: Point = crate::face::EYE_CENTRE;
/// Shut lids meet this far outside the edge of the opening, on the flat of their rims.
const RIM: f64 = 0.45;
/// Height of the line where they meet, as a share of the opening. The upper lid does nearly all
/// of the work.
const MEET: f64 = 0.12;
/// Half the clearance between the opposing rolls over the pupil, in mm.
const SLIT: f64 = 0.009;
/// Nothing beyond this distance from the middle of the eye takes part.
const WIDE: f64 = 20.;

/// Heights of the upper and lower margin above the pivot. `u` is positive towards the temple.
pub(crate) fn aperture(u: f64, side: f64) -> [f64; 2] {
    let t = u / (12.63 + 0.14 * side);
    margins(u, side, (1. - t * t).max(0.))
}

/// The same margins, continued past the corners into the skin beside the eye.
fn beyond(u: f64, side: f64) -> [f64; 2] {
    let t = u / (12.63 + 0.14 * side);
    let d = 1. - t * t;
    margins(u, side, 0.5 * (d + d.hypot(0.28)))
}

fn margins(u: f64, side: f64, s: f64) -> [f64; 2] {
    let t = u / (12.63 + 0.14 * side);
    let tilt = 0.104 * u - 0.76 * t * t + 0.2 * side;
    let upper =
        (3.46 - 0.11 * side) * s.powf(0.76) * (1. - 0.32 * t) - 0.22 * bump(t, 0.68, 0.36) * s;
    let lower =
        -(4.72 + 0.12 * side) * s.powf(0.78) * (1. + 0.21 * t) + 0.54 * bump(t, -0.76, 0.24) * s;
    [tilt + upper, tilt + lower]
}

/// Depth of the front of the eye at a place in the head, for the left side.
pub(crate) fn globe([x, z]: [f64; 2]) -> f64 {
    // Rigid gaze leaves a spherical sclera unchanged. Continue its
    // tangent outside the aperture, as in sculpt/ocular.py.
    const EDGE: f64 = 10.36;
    let r = (x - EYE[0]).hypot(z - EYE[2]);
    let pole = (GLOBE_RADIUS * GLOBE_RADIUS - r.min(EDGE).powi(2)).sqrt();
    let cap = CORNEAL_RISE * (1. - (r / 6.02).powi(2)) * smooth(r, 6.02, 5.32);
    let delta = (r - EDGE).max(0.);
    EYE[1] - pole + delta * EDGE / (pole * (1. + 0.54 * delta)) - cap
}

/// Additional forward depth on the skin where the lashes emerge, in
/// fitted mm. The globe and wet edge keep their fitted locations. A small
/// head still needs a rim, so its bank gains depth as eye scale falls.
/// Apply this once at rest and carry it with the skin in every expression.
pub(crate) fn bank([x, y, z]: Point, scale: f64) -> f64 {
    let u = x.abs() - EYE[0];
    let v = z - EYE[2];
    if u.abs() >= 13. || v.abs() >= 11. || y > -55. {
        return 0.;
    }
    let [upper, lower] = aperture(u, x.signum());
    let h = (v - upper).max(lower - v);
    let depth = globe([x.abs(), z]) - y;
    let falloff = smooth(h, 4.4, 1.4) * smooth(u.abs(), 13., 10.6);
    let shrink = 1. - scale;
    if lower - v > v - upper {
        let bank = smooth(h, 0.10, 0.62) * smooth(depth, 0.22, 1.01);
        let change = 0.18 * bump(u, 0., 5.7) + 1.15 * shrink - 0.13 * smooth(u, 7., 10.);
        falloff * bank * change
    } else {
        // Keep the upper surface a single slope through a blink. Gating
        // on height alone leaves a second lip across the lash shafts.
        // The nasal end rolls further forward as the lids meet.
        let bank = smooth(depth, 0.27, 1.65) * smooth(h, -0.35, 0.);
        let change = 1.67 * shrink - 0.09 - 0.10 * smooth(u, -3., -9.);
        falloff * bank * change
    }
}

/// The edges at which the lids meet, a little outside the opening. They join at both corners.
fn edges(u: f64, side: f64) -> [f64; 2] {
    let [upper, lower] = aperture(u, side);
    let rim = RIM * smooth(upper - lower, 0., 3.);
    [upper + rim, lower - rim]
}

/// In downgaze the lower lid slides down with the upper one. Move each
/// rim by its wet edge's displacement over the globe. Applying the blink
/// warp to each layer separately instead rolls the lower lid *up*.
pub(super) fn follow(side: f64, at: f64, [x, y, z]: Point) -> Option<Point> {
    let (u, v) = (x - EYE[0], z - EYE[2]);
    if y >= -40. || v.abs() > 24. || u.abs() > WIDE {
        return None;
    }
    let [hi, lo] = edges(u, side);
    if hi <= lo {
        return None;
    }
    let [upper, lower] = aperture(u, side);
    let [up, down] = travel(Kind::Follow, u, at, [hi, lo]);
    // Carry the full thickness of each rim. Blend only in the lining
    // behind the opening. Fade out over the longer slope of the cheek
    // and the shorter fold above the eye.
    let open = upper - lower;
    let edge = 0.25 * smooth(open, 0., 4.);
    let t = ((v - lower - edge) / (open - 2. * edge)).clamp(0., 1.);
    let blend = |a: f64, b: f64| b + t * (a - b);
    let hold = if v >= hi {
        smooth(v - hi, 8., 1.6)
    } else {
        smooth(v, -21., -16.)
    };
    let dz = blend(up, down) * hold;
    if dz == 0. {
        return None;
    }
    let depth = |v: f64, d: f64| globe([x, EYE[2] + v + d]) - globe([x, EYE[2] + v]);
    let dy = blend(depth(upper, up), depth(lower, down)) * hold;
    Some([x, y + dy, z + dz])
}

/// How far up each edge goes when an action is on.
fn travel(kind: Kind, u: f64, at: f64, [upper, lower]: [f64; 2]) -> [f64; 2] {
    let open = upper - lower;
    // Actions other than closing fade towards the corners, where the lids are tied down.
    let free = smooth(open, 0., 6.);
    match kind {
        Kind::Close => {
            // Leave room for the two rolls to turn into the canthi.
            // Over the pupil they have almost parallel faces.
            let slit = (SLIT + 0.03 * smooth(u.abs(), 3.7, 8.8)).min(0.1 * open);
            [at * (MEET * open + slit - open), at * (MEET * open - slit)]
        }
        Kind::Follow => {
            // At 25 degrees down the upper rim travels 5.45 mm and the
            // lower 2.95 mm on the reference head. The upper travel
            // has a broad centre. Keep more arch in the lower rim.
            let t = (u.abs() / 12.63).min(1.);
            let arch = 1. - t * t;
            let top = 0.33 * arch + 0.67 * free;
            let bottom = 0.35 * top + 0.65 * arch;
            // Leave the corners attached as the centre slides.
            let tie = 1. - 0.86 * smooth(u.abs(), 7.2, 11.9);
            [-at * 5.45 * top * tie, -at * 2.95 * bottom * tie]
        }
        Kind::LidUp => [1.9 * free, 0.],
        Kind::Tight => [0., 1.9 * free * (1. - 0.012 * u)],
        _ => [0.; 2],
    }
}

/// Rise of one point of the skin around the left eye.
pub(super) fn rise(kind: Kind, side: f64, at: f64, [x, _, z]: Point) -> f64 {
    let (u, v) = (x - EYE[0], z - EYE[2]);
    if u.abs() > WIDE || v.abs() > 24. {
        return 0.;
    }
    if kind == Kind::Close {
        return shut(side, at, u, v);
    }
    let edge = edges(u, side);
    let [up, low] = travel(kind, u, at, edge);
    let [upper, lower] = edge;
    if v >= upper {
        // The plate of the lid moves as one. The fold above it unrolls.
        up * smooth(v - upper, if up < 0. { 13.5 } else { 7.8 }, 0.9)
    } else if v <= lower {
        low * smooth(lower - v, 9., 0.7)
    } else {
        low + (up - low) * (v - lower) / (upper - lower)
    }
}

/// Rise of the skin when the eye shuts. The skin beside the corners gives way a little, so no
/// line shows where the opening ends.
fn shut(side: f64, at: f64, u: f64, v: f64) -> f64 {
    let edge = edges(u, side);
    let [upper, lower] = edge;
    let [up, low] = travel(Kind::Close, u, at, edge);
    let far = beyond(u, side);
    let give = at * (far[0] - far[1]) * smooth(u.abs(), WIDE, 13.5);
    let away = |h: f64, near: f64, far: f64| near + (far - near) * smooth(h, 0.4, 4.5);
    if v >= upper {
        // The plate moves as one, the crease above it unrolls and the brow stays.
        let h = v - upper;
        away(h, up, -(1. - MEET) * give) * smooth(h, 7.5, 0.6).powf(1.6)
    } else if v <= lower {
        let h = lower - v;
        away(h, low, MEET * give) * smooth(h, 9., 0.7)
    } else {
        low + (up - low) * (v - lower) / (upper - lower)
    }
}

/// The skin over a shut eye, as far in front of the globe as the resting lids are. Closing lids
/// slide along it.
pub(crate) struct Cover {
    /// Left eye, then right eye.
    offset: [Field; 2],
}

impl Cover {
    pub(super) fn new(points: impl Iterator<Item = Point> + Clone) -> Self {
        let eye = |side: f64| {
            let near = points.clone().filter_map(move |[x, y, z]| {
                let (u, v) = (x * side - EYE[0], z - EYE[2]);
                if y > -40. || u.abs() > 23. || !(-15. ..23.).contains(&v) {
                    return None;
                }
                let [upper, lower] = edges(u, side);
                let h = (v - upper).max(lower - v);
                // Neither the rims nor the crease belong to the smooth cover.
                let crease = v > upper && (0.6..2.4).contains(&h) && u.abs() < 15.5;
                (h > 0.2 && !crease).then(|| ([u, v], y - globe([u + EYE[0], z])))
            });
            Field::new([-24., -16.], 0.5, [96, 80], 12, near)
        };
        Self {
            offset: [eye(1.), eye(-1.)],
        }
    }

    fn depth(&self, side: f64, to: [f64; 2]) -> f64 {
        let offset = &self.offset[usize::from(side < 0.)];
        globe(to) + offset.at([to[0] - EYE[0], to[1] - EYE[2]])
    }

    /// Rise of a point on the inner wall as the lids come together.
    pub(super) fn travel(&self, side: f64, at: f64, [x, y, z]: Point, rise: f64) -> f64 {
        let (u, v) = (x - EYE[0], z - EYE[2]);
        if u.abs() > WIDE || v.abs() > 24. {
            return rise;
        }
        // The two walls and their attachment share the same vertical
        // travel at the ends of the opening. Holding just the back
        // wall still twists a triangle spanning two adjacent courses.
        let [upper, lower] = edges(u, side);
        let inside = smooth((upper - v).min(v - lower), 0.57, 1.25)
            * smooth(y - globe([x, z]), 1.85, 2.85)
            * smooth(u.abs(), 14., 10.);
        let carry = 1. - 0.05 * smooth(u.abs(), 10.72, 11.52);
        carry * (rise + at * 0.018 * inside * (v - 0.5 * (upper + lower)))
    }

    /// Depth of a point that closing takes from `q` to another place on the front of the face.
    pub(super) fn follow(&self, side: f64, at: f64, q: Point, to: [f64; 2]) -> f64 {
        let from = [q[0], q[2]];
        let (front, eye) = (self.depth(side, from), globe(from));
        let (front_to, eye_to) = (self.depth(side, to), globe(to));
        let (u, v) = (q[0] - EYE[0], q[2] - EYE[2]);
        let [upper, lower] = edges(u, side);
        if q[1] >= eye {
            // As the fissure closes the pocket also gets shallower.
            // Keep the wet edge seated, then compress the lining in
            // depth. At full pressure d becomes 0.32 d / (d + 0.32),
            // still increasing, so the walls keep their depth order.
            let d = (q[1] - eye - 0.14).max(0.);
            let press = smooth(u.abs(), 4., 8.4)
                * smooth(u.abs(), 13.2, 11.)
                * smooth((upper - v).min(v - lower), -0.2, 0.38);
            return eye_to + q[1] - eye - at * press * d * d / (d + 0.32);
        }
        let h = v - upper;
        let crease = smooth(h, 0.3, 0.9) * smooth(h, 3.6, 2.4) * smooth(u.abs(), 17., 13.);
        let deep = (q[1] - front) * (1. - at * crease);
        // Rims keep their place between the skin and the eye.
        let thick = if deep > 0. {
            (eye_to - front_to).max(0.3) / (eye - front).max(0.3)
        } else {
            1.
        };
        // The outer plate rolls onto the closed eye. Depth from the
        // relaxed facial field alone carries the temporal crease into
        // the shelf as a second bulge. Return the lash bank towards the
        // globe without moving the inner edge that seals the aperture.
        let bank = v - aperture(u, side)[0];
        let roll = smooth(bank, 0.44, 0.79) * smooth(bank, 3.7, 1.6);
        let plate = 0.49 * smooth(u, -7., 8.) * smooth(u, 13.2, 10.);
        let arch = 0.15 * bump(u, -1.9, 4.8) + 0.32 * bump(u, -12.9, 2.);
        // A little extra support where the upper lid folds over the
        // outer corner. The greatest flexion is halfway through closure.
        let fold = 0.27 * bump(u, 13.3, 1.4) * smooth(u, 16., 14.);
        let relief = (at * (plate + at * arch) - 4. * at * (1. - at) * fold)
            * roll
            * smooth(eye - q[1], 0.3, 1.3);
        front_to + deep * thick + relief
    }
}

/// As a blink closes the outer corner, the rim must clear the rotating
/// globe. The support is in the chart of the closed lid. Moving the two
/// margins in depth together leaves their height order unchanged.
pub(super) fn outer_rim([x, y, z]: Point, strength: f64) -> f64 {
    let (u, v) = (x - EYE[0], z - EYE[2]);
    0.85 * smooth(strength, 0.2, 1.)
        * bump(u, 13., 3.4)
        * bump(v, -0.4, 4.6)
        * smooth(u, 5., 9.)
        * smooth(u, WIDE, 16.)
        * smooth(v.abs(), 14., 9.)
        * smooth(y, -40., -52.)
}

/// Share by which a point follows the globe and not the bone around it.
pub(super) fn hold(side: f64, [x, _, z]: Point) -> f64 {
    let (u, v) = (x - EYE[0], z - EYE[2]);
    let [upper, lower] = aperture(u, side);
    smooth(v - upper, 10.5, 3.5) * smooth(lower - v, 8., 2.5) * smooth(u.abs(), 23., 15.)
}

/// Turn of the lid about the axis from ear to ear, in radians, at a point on its edge. Lashes
/// turn with it.
pub(crate) fn turn(from: Point, to: Point) -> f64 {
    let slope = |p: Point| {
        let at = |dz: f64| globe([p[0].abs(), p[2] + dz]);
        (at(0.4) - at(-0.4)).atan2(0.8)
    };
    slope(from) - slope(to)
}

/// Distance outside the opening, for actions that must leave the lids alone.
pub(super) fn clear_of(side: f64, x: f64, z: f64) -> f64 {
    let (u, v) = (x - EYE[0], z - EYE[2]);
    let [upper, lower] = aperture(u, side);
    let beside = (u.abs() - 14.6).max(0.);
    beside + (v - upper).max(lower - v).max(0.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_down_tracks_both_edges_over_the_globe() {
        for side in [-1., 1.] {
            let [upper, lower] = aperture(0., side);
            for at in [0.5, 0.8, 1.] {
                for (height, travel) in [(upper, 5.45), (lower, 2.95)] {
                    let z = EYE[2] + height;
                    let x = EYE[0];
                    let p = [x, globe([x, z]) - 0.25, z];
                    let to = follow(side, at, p).unwrap();
                    assert!((to[2] - z + at * travel).abs() < 1e-9);
                    assert!((globe([x, to[2]]) - to[1] - 0.25).abs() < 1e-9);
                    assert!(follow(side, 0., p).is_none());
                }
            }
            assert!(follow(side, 1., [EYE[0] + 14., -72., EYE[2]]).is_none());
        }
    }

    /// The recipe of the resting lids and the copy above must change together. The heights come
    /// from `aperture` in the recipe.
    #[test]
    fn margins_are_those_of_the_recipe() {
        let recipe = include_str!("../../../../tools/sculpt/ocular.py");
        for line in [
            "    w=12.63+.14*side\n",
            "    tilt=.104*u-.76*t*t+.2*side\n",
            "    upper=tilt+(3.46-.11*side)*s**.76*(1-.32*t)-.22*bell(t,.68,.36)*s\n",
            "    lower=tilt-(4.72+.12*side)*s**.78*(1+.21*t)+.54*bell(t,-.76,.24)*s\n",
            "RADIUS=12.10\n",
            "EDGE=10.36\n",
            "RISE=1.08\n",
            "    return RISE*(1.-(r/6.02)**2)*between(r,6.02,5.32)\n",
        ] {
            assert!(recipe.contains(line), "the recipe no longer has {line}");
        }
        for (u, side, heights) in [
            (-12., 1., [-0.8661, -2.4116]),
            (-5., 1., [2.8853, -4.2945]),
            (0., 1., [3.5438, -4.6400]),
            (4., 1., [3.2578, -4.2177]),
            (11., 1., [1.6027, -1.2066]),
            (-12., -1., [-1.4850, -2.6255]),
            (-5., -1., [2.6849, -4.4705]),
            (0., -1., [3.3638, -4.8000]),
            (4., -1., [3.0165, -4.3739]),
            (11., -1., [1.1418, -1.3445]),
        ] {
            let own = aperture(u, side);
            for (a, b) in own.iter().zip(heights) {
                assert!(
                    f64::abs(a - b) < 1e-4,
                    "side {side}, {u} mm: {own:?}, {heights:?}"
                );
            }
        }
    }

    /// Cover the two end columns too. A closing groove still shows a
    /// thin wedge of sclera if the travel fades before the canthus.
    #[test]
    fn shut_lids_leave_no_slit() {
        for side in [1., -1.] {
            // Include every original quarter-millimetre sample.
            for i in -276..=268 {
                let u = 0.05 * f64::from(i);
                let edge = edges(u, side);
                let [up, low] = travel(Kind::Close, u, 1., edge);
                let gap = edge[0] + up - edge[1] - low;
                assert!((0. ..0.1).contains(&gap), "side {side}, {u} mm: {gap} mm");
            }
        }
    }

    #[test]
    fn the_lining_compresses_in_depth_behind_the_wet_edge() {
        let cover = Cover::new(std::iter::empty());
        for side in [-1., 1.] {
            for u in [-10., -9., 9., 10.] {
                let [a, b] = aperture(u, side);
                let from = [EYE[0] + u, EYE[2] + (a + b) / 2.];
                let eye = globe(from);
                for at in [0., 0.5, 1.] {
                    let to = [from[0], from[1] + shut(side, at, u, from[1] - EYE[2])];
                    let depth = |d| {
                        let p = [from[0], eye + d, from[1]];
                        cover.follow(side, at, p, to) - globe(to)
                    };
                    for d in [0., 0.07, 0.14] {
                        assert!((depth(d) - d).abs() < 1e-10);
                    }
                    for i in 0..70 {
                        let d = f64::from(i) * 0.05;
                        assert!(depth(d + 0.05) > depth(d));
                        assert!(depth(d) <= d + 1e-10);
                    }
                    if at == 1. {
                        assert!(depth(3.) < 0.5);
                    }
                }
            }
        }
    }

    #[test]
    fn the_outer_rim_covers_the_lateral_sclera_without_lifting_the_brow() {
        let at = |u: f64, v: f64, strength| outer_rim([EYE[0] + u, -66., EYE[2] + v], strength);
        assert_eq!(at(13., 0., 0.), 0.);
        assert!(at(12.5, -0.4, 1.) > 0.6);
        assert!(at(13., 0., 0.5) < at(13., 0., 1.));
        for [u, v] in [[-13., 0.], [0., 0.], [13., 15.], [WIDE, 0.]] {
            assert_eq!(at(u, v, 1.), 0.);
        }
    }

    /// Heights keep their order, so the lids neither fold nor cross.
    #[test]
    fn closing_keeps_the_order_of_heights() {
        for side in [1., -1.] {
            for at in [0.25, 0.5, 1.] {
                for i in -39..=39 {
                    let u = 0.5 * f64::from(i);
                    let to = |v: f64| v + shut(side, at, u, v);
                    let mut v = -23.;
                    while v < 23. {
                        let step = to(v + 0.05) - to(v);
                        assert!(step > 0., "side {side}, {at}, {u}, {v}: {step}");
                        v += 0.05;
                    }
                }
            }
        }
    }
}
