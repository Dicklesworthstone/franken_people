//! Write the facial actions of a clip as morph targets of the detailed head. Skin, tear lines,
//! brows and lashes each get the shapes that move them, and share one set of strengths.
mod lip;
use super::{mesh::seat, pack::Part, wet::RING as WET_RING};
use crate::{
    Body, Point, Sample,
    expression::{Base, Channel, Fit, Kind, Knot, brow_moved, channels, lash_turn, moved},
    gltf::{Buffer, extra_channel},
    math::{add, arc, axis, cross, dot, mul, normals, rot, sub},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

/// Share by which a point of a part follows the jaw.
fn share(part: &Part, i: usize, jaw: u8) -> f64 {
    let joints = part.joints[4 * i..4 * i + 4].iter().zip(part.weights[i]);
    joints.filter(|(j, _)| **j == jaw).map(|(_, w)| w).sum()
}

/// Smoothed surfaces of the authored face.
fn base(face: &Part, jaw: u8) -> &'static Base {
    static BASE: OnceLock<Base> = OnceLock::new();
    BASE.get_or_init(|| {
        let marks = face.rest_mm.iter().zip(&face.landmarks).enumerate();
        let points = marks.map(|(i, (&p, mark))| (p, mark.recess != 0., share(face, i, jaw)));
        Base::new(&points.collect::<Vec<_>>())
    })
}

/// A lash or wet station on the fitted lid. Use the same triangle for every
/// action, including any adjustments made to keep a thin fold from inverting.
#[derive(Clone, Copy)]
pub(super) struct LidRoot {
    pub triangle: [u32; 3],
    pub weights: Point,
}

impl LidRoot {
    pub(super) fn at(self, field: &[Point]) -> Point {
        self.triangle
            .into_iter()
            .zip(self.weights)
            .fold([0.; 3], |p, (i, w)| add(p, mul(field[i as usize], w)))
    }
}

/// A strand of a brow or a lash row. It moves with its root and keeps its shape.
pub(super) struct Strand {
    pub lid: Option<LidRoot>,
    /// First point and the one after the last.
    pub points: [usize; 2],
    pub rest: Point,
    pub root: Point,
}

/// Fitted displacements of the points of a part, and the changes of their normals.
pub(super) struct Bend {
    driver: Driver,
    shift: Vec<Point>,
    turned: Vec<Point>,
}

impl Bend {
    /// Displace each complete section of the meniscus with its original
    /// triangle. Turning the sweep about that moving axis keeps the centre
    /// attached even when the adjacent lash bank is nearly vertical.
    pub(super) fn on_rim(part: &Part, mapped: &[Point], face: &[Bend]) -> Vec<Self> {
        let rest = normals(mapped, &part.faces);
        let follow = |motion: &Bend| {
            let mut shift = Vec::with_capacity(mapped.len());
            for pin in &part.rim {
                shift.extend([pin.at(&motion.shift); WET_RING]);
            }
            if shift.iter().all(|&d| d == [0.; 3]) {
                return None;
            }
            turn_rings(mapped, &mut shift);
            Some(Self::driven(
                motion.driver.clone(),
                part,
                mapped,
                &rest,
                shift,
            ))
        };
        face.iter().filter_map(follow).collect()
    }

    fn new(
        channel: Channel,
        part: &Part,
        mapped: &[Point],
        rest: &[Point],
        shift: Vec<Point>,
    ) -> Self {
        Self::driven(Driver::Face(channel), part, mapped, rest, shift)
    }
    fn driven(
        driver: Driver,
        part: &Part,
        mapped: &[Point],
        rest: &[Point],
        shift: Vec<Point>,
    ) -> Self {
        let bent: Vec<_> = mapped
            .iter()
            .zip(&shift)
            .map(|(&p, &d)| add(p, d))
            .collect();
        let turned = normals(&bent, &part.faces);
        let turned = turned.iter().zip(rest).map(|(&n, &r)| sub(n, r)).collect();
        Self {
            driver,
            shift,
            turned,
        }
    }

    pub(super) fn moves(&self, i: usize) -> bool {
        self.shift[i] != [0.; 3] || self.turned[i] != [0.; 3]
    }
}

#[derive(Clone)]
enum Driver {
    Face(Channel),
    Lip(&'static str, std::sync::Arc<[f64]>),
    Fold(super::lake::Lift),
}

impl Driver {
    fn name(&self) -> String {
        match self {
            Self::Face(c) => c.name(),
            Self::Lip(name, _) => name.to_string(),
            Self::Fold(fold) => format!("{}.semilunar_fold", fold.side.name()),
        }
    }

    fn weight(&self, i: usize, s: &Sample) -> f64 {
        match self {
            Self::Face(c) => c.weight(&s.frame.strengths),
            Self::Fold(fold) => fold.weights[i],
            Self::Lip(_, weights) => weights[i],
        }
    }
}

/// The shapes of one mesh: its morph targets, and the channel behind each.
pub(super) struct Shapes {
    targets: Vec<Value>,
    channels: Vec<Driver>,
}

/// The channels that a clip uses.
pub(super) struct Acting<'a> {
    body: &'a Body,
    base: &'static Base,
    active: Vec<Channel>,
    samples: &'a [Sample],
    jaw: u8,
    fit: Fit<'a>,
}

/// Translate a wet ring with its lid and turn its plane with the tangent.
/// At a squint the nasal end can swing almost across its old plane. Keeping
/// the old orientation there lets two neighbouring rings slice each other.
fn turn_rings(points: &[Point], shift: &mut [Point]) {
    let mean = |ring: &[Point; WET_RING]| {
        mul(
            ring.iter().copied().fold([0.; 3], add),
            1. / WET_RING as f64,
        )
    };
    let (rings, tail) = points.as_chunks::<WET_RING>();
    debug_assert!(tail.is_empty());
    let (shifts, tail) = shift.as_chunks_mut::<WET_RING>();
    debug_assert!(tail.is_empty());
    debug_assert_eq!(rings.len(), shifts.len());
    let centres: Vec<_> = rings.iter().map(mean).collect();
    let moved: Vec<_> = centres
        .iter()
        .zip(shifts.iter())
        .map(|(&c, d)| add(c, d[0]))
        .collect();
    for (k, (group, by)) in rings.iter().zip(shifts).enumerate() {
        let a = k.saturating_sub(1);
        let b = (k + 1).min(rings.len() - 1);
        let from = sub(centres[b], centres[a]);
        let to = sub(moved[b], moved[a]);
        let turn = arc(from, to);
        for (&p, d) in group.iter().zip(by) {
            let arm = sub(p, centres[k]);
            *d = add(*d, sub(rot(turn, arm), arm));
        }
    }
}

/// Cosine between a triangle and the skin around it, from the normals at its corners.
fn facing(points: &[Point], normal: &[Point], f: &[u32; 3]) -> f64 {
    let [a, b, c] = f.map(|i| points[i as usize]);
    let own = cross(sub(b, a), sub(c, a));
    let near = f.iter().fold([0.; 3], |n, &i| add(n, normal[i as usize]));
    dot(own, near) / (dot(own, own) * dot(near, near)).sqrt().max(1e-30)
}

/// Use the direction of the adjacent skin to tell which way a fold faces.
/// A narrow triangle can still have a reliable orientation.
fn sound_faces(points: &[Point], rest: &[Point], faces: &[[u32; 3]]) -> Vec<[u32; 3]> {
    faces
        .iter()
        .filter(|f| facing(points, rest, f) > 0.5)
        .copied()
        .collect()
}

/// Least height of a triangle in millimetres.
fn height(points: &[Point], f: &[u32; 3]) -> f64 {
    let [a, b, c] = f.map(|i| points[i as usize]);
    let sides = [sub(b, a), sub(c, b), sub(a, c)];
    let area = dot(cross(sides[0], sides[1]), cross(sides[0], sides[1])).sqrt();
    let longest = sides.iter().map(|&s| dot(s, s)).fold(0., f64::max).sqrt();
    area / longest.max(1e-30)
}

/// Let the thin triangles that a shape almost turns move as one. The corner across from the longest
/// side may leave that side by a small part of the height only. Shapes add up, so a mix of a few of
/// them does not turn such a triangle either. Points that a shape leaves alone stay.
fn stiffen(
    points: &[Point],
    faces: &[[u32; 3]],
    sound: &[[u32; 3]],
    shift: &mut Vec<Point>,
    free: &[bool],
) {
    /// Triangles lower than this can turn, in millimetres.
    const THIN: f64 = 0.5;
    /// Part of its height by which a corner may leave the longest side.
    const SLACK: f64 = 0.25;
    const ROUNDS: usize = 8;
    let start = shift.clone();
    let risky: Vec<_> = sound
        .iter()
        .filter(|f| f.iter().any(|&i| free[i as usize]) && height(points, f) < THIN)
        .collect();
    let mut bars = BTreeMap::new();
    for _ in 0..ROUNDS {
        let bent: Vec<_> = points
            .iter()
            .zip(&*shift)
            .map(|(&p, &d)| add(p, mul(d, 2.)))
            .collect();
        let normal = normals(&bent, faces);
        let before = bars.len();
        for f in &risky {
            if facing(&bent, &normal, f) > 0.2 {
                continue;
            }
            let long = |k: usize| {
                let side = sub(points[f[(k + 1) % 3] as usize], points[f[k] as usize]);
                dot(side, side)
            };
            let k = (0..3).fold(0, |a, b| if long(b) > long(a) { b } else { a });
            let [a, b, c] = [0, 1, 2].map(|i| f[(k + i) % 3] as usize);
            let along = dot(sub(points[c], points[a]), sub(points[b], points[a])) / long(k);
            bars.insert(
                [a, b, c],
                ([along - 1., -along, 1.], SLACK * height(points, f)),
            );
        }
        if bars.len() == before {
            return;
        }
        shift.clone_from(&start);
        for _ in 0..200 {
            let mut done = true;
            for (at, (share, most)) in &bars {
                let mut off = [0.; 3];
                for (&i, &s) in at.iter().zip(share) {
                    off = add(off, mul(shift[i], s));
                }
                let far = dot(off, off).sqrt();
                let give = at.iter().zip(share).filter(|(i, _)| free[**i]);
                let sum: f64 = give.clone().map(|(_, s)| s * s).sum();
                if far <= 1.02 * most || sum == 0. {
                    continue;
                }
                done = false;
                for (&i, &s) in give {
                    shift[i] = sub(shift[i], mul(off, (1. - most / far) * s / sum));
                }
            }
            if done {
                break;
            }
        }
    }
}

/// A seal cancels part of the jaw rotation. Adjacent vertices can need
/// different corrections to move together. Constrain their final travel
/// and undo the joint only on the additional motion the constraint needs.
fn support_folds(
    points: &[Point],
    faces: &[[u32; 3]],
    sound: &[[u32; 3]],
    shift: &mut Vec<Point>,
    hinge: Point,
    opening_deg: f64,
    weight: impl Fn(usize) -> f64,
) {
    let free: Vec<_> = shift.iter().map(|d| *d != [0.; 3]).collect();
    if opening_deg == 0. {
        stiffen(points, faces, sound, shift, &free);
        return;
    }
    let turn = axis([1., 0., 0.], opening_deg);
    let travel = |i: usize, by: Point| {
        let arm = sub(add(points[i], by), hinge);
        add(by, mul(sub(rot(turn, arm), arm), weight(i)))
    };
    let mut motion = shift
        .iter()
        .enumerate()
        .map(|(i, &by)| travel(i, by))
        .collect();
    stiffen(points, faces, sound, &mut motion, &free);
    // The corner turns through a narrow wedge as the jaw opens.
    // Check its orientation *after* skinning, then transport only the
    // adjustment back into the pre-rotation shape.
    if opening_deg >= 16. {
        let lip: Vec<_> = sound
            .iter()
            .copied()
            .filter(|f| {
                f.iter().any(|&i| {
                    let i = i as usize;
                    free[i] && (points[i][0].abs() < 35.) && weight(i) > 0.05
                })
            })
            .collect();
        turn_surface(points, faces, &lip, None, &mut motion, Some(&free));
    }
    let angle = opening_deg.to_radians().sin_cos();
    for (i, by) in shift.iter_mut().enumerate() {
        if free[i] {
            let correction = sub(motion[i], travel(i, *by));
            *by = add(*by, Fit::before_jaw(weight(i), angle, correction));
        }
    }
}

/// Even out a shape where it would turn a triangle over, as in the narrow pockets at the corners
/// of the eyes and the mouth, where one row of points stays and the next one goes. `flat` are the
/// triangles that lie in the skin at rest, and `pose` is what the joints do to a point that has
/// moved. A pass that does not help is undone.
fn even(
    points: &[Point],
    faces: &[[u32; 3]],
    flat: &[[u32; 3]],
    shift: &mut Vec<Point>,
    pose: impl Fn(usize, Point) -> Point,
) {
    const PASSES: usize = 24;
    const LEAST: f64 = 0.3;
    let mut best = ((usize::MAX, 0.), shift.clone());
    for pass in 0..=PASSES {
        let bent: Vec<_> = (0..points.len())
            .map(|i| pose(i, add(points[i], shift[i])))
            .collect();
        let normal = normals(&bent, faces);
        let mut lack = (0, 0.);
        let mut tight: BTreeSet<u32> = BTreeSet::new();
        for f in flat {
            let to = facing(&bent, &normal, f);
            if to < LEAST && f.iter().any(|&i| shift[i as usize] != [0.; 3]) {
                lack.0 += usize::from(to < 0.);
                lack.1 += LEAST - to;
                tight.extend(f);
            }
        }
        if lack < best.0 {
            best = (lack, shift.clone());
        }
        if tight.is_empty() || pass == PASSES {
            break;
        }
        let mut mean: BTreeMap<u32, (Point, f64)> = BTreeMap::new();
        for f in faces {
            for (k, i) in f.iter().enumerate().filter(|(_, i)| tight.contains(i)) {
                let near = [f[(k + 1) % 3], f[(k + 2) % 3]].map(|j| shift[j as usize]);
                let sum = mean.entry(*i).or_default();
                *sum = (add(sum.0, add(near[0], near[1])), sum.1 + 2.);
            }
        }
        for (i, (sum, count)) in mean {
            let own = &mut shift[i as usize];
            *own = mul(add(*own, mul(sum, 1. / count)), 0.5);
        }
    }
    *shift = best.1;
}

/// Thin triangles in the recess behind each corner turn through nearly a
/// right angle during a blink. Correct the last knot against the path from
/// half closure, including the nearly closed states in which the rows turn
/// most quickly. The lining should face the same way as the surrounding
/// skin. Move the smallest amount along the gradient of projected area.
fn turn_lining(
    points: &[Point],
    faces: &[[u32; 3]],
    sound: &[[u32; 3]],
    half: &[Point],
    shift: &mut [Point],
) {
    turn_surface(points, faces, sound, Some(half), shift, None)
}

fn turn_surface(
    points: &[Point],
    faces: &[[u32; 3]],
    sound: &[[u32; 3]],
    half: Option<&[Point]>,
    shift: &mut [Point],
    mobile: Option<&[bool]>,
) {
    use crate::math::{length, unit};
    const LIMIT: f64 = 0.12;
    const PATH: [f64; 8] = [0.28, 0.52, 0.68, 0.78, 0.86, 0.93, 0.98, 1.];
    let free: Vec<_> = shift
        .iter()
        .enumerate()
        .map(|(i, d)| mobile.map_or(*d != [0.; 3], |mask| mask[i]))
        .collect();
    let moving: Vec<_> = sound
        .iter()
        .copied()
        .filter(|f| f.iter().any(|&i| free[i as usize]))
        .collect();
    let path = if half.is_some() { &PATH[..] } else { &[1.][..] };
    let mut bent = points.to_vec();
    let mut normal = vec![[0.; 3]; points.len()];
    let mut dirty = vec![true; points.len()];
    let mut near = dirty.clone();
    let mut ring = vec![false; points.len()];
    for f in &moving {
        for &i in f {
            ring[i as usize] = true;
        }
    }
    let skin: Vec<_> = faces
        .iter()
        .copied()
        .filter(|f| f.iter().any(|&i| ring[i as usize]))
        .collect();
    for _ in 0..60 {
        // Changing a point changes its neighbours' normals and hence
        // the facing of any triangle incident on those neighbours.
        near.fill(false);
        for f in &skin {
            if f.iter().any(|&i| dirty[i as usize]) {
                for &i in f {
                    near[i as usize] = true;
                }
            }
        }
        let active: Vec<_> = moving
            .iter()
            .copied()
            .filter(|f| f.iter().any(|&i| near[i as usize]))
            .collect();
        ring.fill(false);
        for f in &active {
            for &i in f {
                ring[i as usize] = true;
            }
        }
        let local: Vec<_> = skin
            .iter()
            .copied()
            .filter(|f| f.iter().any(|&i| ring[i as usize]))
            .collect();
        for f in &local {
            for &i in f {
                ring[i as usize] = true;
            }
        }
        let ids: Vec<_> = ring
            .iter()
            .enumerate()
            .filter_map(|(i, &used)| used.then_some(i))
            .collect();
        dirty.fill(false);
        for &t in path {
            for &i in &ids {
                bent[i] = add(
                    points[i],
                    add(
                        mul(half.map_or([0.; 3], |mid| mid[i]), 1. - t),
                        mul(shift[i], t),
                    ),
                );
                normal[i] = [0.; 3];
            }
            for f in &local {
                let [a, b, c] = f.map(|i| bent[i as usize]);
                let n = cross(sub(b, a), sub(c, a));
                for &i in f {
                    let dst = &mut normal[i as usize];
                    *dst = add(*dst, n);
                }
            }
            for &i in &ids {
                normal[i] = unit(normal[i]);
            }
            for f in &active {
                let [a, b, c] = f.map(|i| bent[i as usize]);
                let n = cross(sub(b, a), sub(c, a));
                let around = unit(f.iter().fold([0.; 3], |v, &i| add(v, normal[i as usize])));
                let desired = LIMIT * length(n);
                let actual = dot(around, n);
                if actual >= desired {
                    continue;
                }
                let [p, q, r] = f.map(|i| points[i as usize]);
                let margin = 0.02 * length(cross(sub(q, p), sub(r, p)));
                let k = sub(around, mul(unit(n), LIMIT));
                let gradients = [sub(b, c), sub(c, a), sub(a, b)].map(|e| cross(e, k));
                let denom = gradients
                    .iter()
                    .zip(f)
                    .filter(|(_, i)| free[**i as usize])
                    .map(|(&g, _)| dot(g, g))
                    .sum::<f64>();
                if denom < 1e-20 {
                    continue;
                }
                let step = 0.74 * (desired.max(margin) - actual) / denom;
                for (&index, g) in f.iter().zip(gradients) {
                    let i = index as usize;
                    if free[i] {
                        let d = mul(g, step);
                        bent[i] = add(bent[i], d);
                        shift[i] = add(shift[i], mul(d, 1. / t));
                        dirty[i] |= dot(d, d) >= 1e-12;
                    }
                }
            }
        }
        if !dirty.iter().any(|&updated| updated) {
            break;
        }
    }
}

impl<'a> Acting<'a> {
    pub(super) fn new(body: &'a Body, face: &Part, samples: &'a [Sample]) -> Option<Self> {
        let used = |c: &Channel| samples.iter().any(|s| c.weight(&s.frame.strengths) > 0.);
        let active: Vec<_> = channels().filter(used).collect();
        let jaw = body.index("jaw").ok()?;
        (!active.is_empty()).then(|| Self {
            body,
            base: base(face, jaw as u8),
            active,
            samples,
            jaw: jaw as u8,
            fit: Fit::new(
                move |p| seat(body, p),
                mul(body.joints()[jaw].head_m, 1000.),
            ),
        })
    }

    // Fitting the inner brow point by point spreads the roots of the
    // hairs as the moving skin leaves the rigid part of the eye socket.
    // Carry hair and skin together. Measure the rise and sideways pull
    // in eye diameters. Keep depth on the fitted contour of the brow.
    fn carried(&self, kind: Kind, p: Point, to: Point) -> Point {
        use crate::shape::smooth;
        let mut by = sub(seat(self.body, to), seat(self.body, p));
        if matches!(kind, Kind::BrowIn | Kind::BrowOut | Kind::BrowLow) {
            let bank = smooth(p[2], 1691., 1699.)
                * smooth(p[2], 1726., 1710.)
                * smooth(p[0].abs(), 5., 14.);
            let same = mul(sub(to, p), self.body.shape.eye_scale());
            for i in [0, 2] {
                by[i] += bank * (same[i] - by[i]);
            }
        }
        by
    }

    /// Fitted displacement in millimetres of every point of a part.
    fn shifts(&self, channel: Channel, part: &Part, mapped: &[Point]) -> Option<Vec<Point>> {
        use crate::{face::EYE_CENTRE, shape::smooth};
        let kind = channel.kind();
        let orbit =
            matches!(kind, Kind::Close | Kind::Follow | Kind::Tight | Kind::LidUp).then(|| {
                let mut centre = EYE_CENTRE;
                centre[0] *= channel.side();
                let eye = seat(self.body, centre);
                (eye, centre[0] / eye[0])
            });
        let mut any = false;
        let shifts = part
            .rest_mm
            .iter()
            .enumerate()
            .map(|(i, &p)| {
                let Some(to) = moved(self.base, channel, p, (share(part, i, self.jaw), &self.fit))
                else {
                    return [0.; 3];
                };
                let mut d = self.carried(kind, p, to);
                if let Some((eye, unit)) = orbit {
                    // The globe is rigid through the margins. Keep lid action
                    // inside this person's socket even on a narrow face.
                    let [x, _, z] = mul(sub(mapped[i], eye), unit);
                    let across = smooth(x.abs(), 19.1, 16.);
                    if kind == Kind::Follow && z < 0. {
                        // Carry the lower bank through the turn of the globe,
                        // without letting a steep cheek amplify its depth.
                        let rigid = mul(sub(to, p), self.body.shape.eye_scale());
                        let a = smooth(z, -3., -6.);
                        d = mul(
                            add(mul(d, 1. - a), mul(rigid, a)),
                            smooth(z, -14., -6.) * across,
                        );
                    } else {
                        d = mul(d, smooth(z.abs(), 13.45, 10.6) * across);
                    }
                }
                any |= d != [0.; 3];
                d
            })
            .collect();
        any.then_some(shifts)
    }

    /// What every channel does to a part of the head.
    pub(super) fn bends(&self, part: &Part, mapped: &[Point]) -> Vec<Bend> {
        let rest = normals(mapped, &part.faces);
        let sound = sound_faces(mapped, &rest, &part.faces);
        // Smooth the broad skin only. Keep the finer folds in the
        // checks for a turn of the mouth or eyelid lining.
        let flat: Vec<_> = sound
            .iter()
            .filter(|f| height(mapped, f) > 0.03)
            .copied()
            .collect();
        let bend = |channel: Channel, half: Option<&[Point]>| {
            let mut shift = self.shifts(channel, part, mapped)?;
            let (hinge, turn) = (self.fit.jaw(), axis([1., 0., 0.], channel.jaw_deg()));
            even(mapped, &part.faces, &flat, &mut shift, |i, p| {
                let arm = sub(p, hinge);
                add(p, mul(sub(rot(turn, arm), arm), share(part, i, self.jaw)))
            });
            if let Some(half) = half {
                turn_lining(mapped, &part.faces, &sound, half, &mut shift);
            }
            if channel.of_mouth() {
                support_folds(
                    mapped,
                    &part.faces,
                    &sound,
                    &mut shift,
                    hinge,
                    channel.jaw_deg(),
                    |i| share(part, i, self.jaw),
                );
                crate::expression::gather_corners(channel, &part.rest_mm, &mut shift);
            }
            Some(Bend::new(channel, part, mapped, &rest, shift))
        };
        let mut out: Vec<Bend> = Vec::new();
        for &channel in &self.active {
            // A clip may contain only the full blink. Its shape must
            // agree with one exported alongside the half-closed knot.
            let built;
            let mut half = None;
            if channel.kind() == Kind::Close && channel.knot == Knot::Full {
                let prev=out.last().filter(|b| matches!(b.driver,Driver::Face(c)if c.slot==channel.slot && c.knot==Knot::Half));
                built = if prev.is_none() {
                    bend(
                        Channel {
                            knot: Knot::Half,
                            ..channel
                        },
                        None,
                    )
                } else {
                    None
                };
                half = prev.or(built.as_ref()).map(|b| b.shift.as_slice());
            }
            if let Some(b) = bend(channel, half) {
                out.push(b);
            }
        }
        lip::add_thickness(self, part, mapped, &rest, &mut out);
        out
    }

    /// Shapes of the strands that grow from moving skin. `skip` points come before them.
    pub(super) fn strands(
        &self,
        face: &[Bend],
        strands: &[Strand],
        skip: usize,
        at: &[Point],
        normal: &[Point],
        data: &mut Buffer,
    ) -> Shapes {
        let mut shapes = Shapes::none();
        for &channel in &self.active {
            let mut shift = vec![[0.; 3]; at.len()];
            let mut turned = shift.clone();
            let mut any = false;
            let skin = face.iter().find(|bend| {
                matches!(bend.driver,Driver::Face(c) if (c.slot,c.knot)==(channel.slot,channel.knot))
            });
            for s in strands {
                let goes = |p: Point| {
                    let to = brow_moved(self.base, channel, p, &self.fit)?;
                    Some(self.carried(channel.kind(), p, to))
                };
                let [first, end] = s.points.map(|i| i - skip);
                let (by, turn) = if let Some(pin) = s.lid {
                    let Some(skin) = skin else { continue };
                    let by = pin.at(&skin.shift);
                    if by == [0.; 3] {
                        continue;
                    }
                    // Keep the shaft's arc about the globe. The displacement
                    // belongs to the exported lid, even at the corners.
                    let to = moved(self.base, channel, s.rest, (0., &self.fit)).unwrap_or(s.rest);
                    // In downward gaze the shelf slides with the globe.
                    // Its lashes turn less than during a rolling blink.
                    let turn = lash_turn(s.rest, to);
                    let angle = if channel.kind() == Kind::Follow {
                        // The lower fringe fans forward as the margin
                        // recedes. Follow the displacement of its pin.
                        let low =
                            crate::shape::smooth(s.rest[2] - crate::face::EYE_CENTRE[2], 0., -2.);
                        let arc = by[2] / (self.body.shape.eye_scale() * crate::face::GLOBE_RADIUS);
                        0.2 * turn + 0.95 * low * arc
                    } else {
                        0.68 * turn
                    };
                    (by, axis([1., 0., 0.], angle.to_degrees()))
                } else {
                    let Some(by) = goes(s.rest) else { continue };
                    // The hair lies on the skin and turns with it, about the line of sight.
                    let [x, _, z] = sub(at[end - 1], s.root);
                    let tip = goes([s.rest[0] + x, s.rest[1], s.rest[2] + z]);
                    let far = tip.unwrap_or([0.; 3]);
                    let (tx, tz) = (x + far[0] - by[0], z + far[2] - by[2]);
                    let angle = (z * tx - x * tz).atan2(x * tx + z * tz);
                    (by, axis([0., 1., 0.], angle.to_degrees()))
                };
                any = true;
                for i in first..end {
                    let arm = sub(at[i], s.root);
                    shift[i] = add(by, sub(rot(turn, arm), arm));
                    turned[i] = sub(rot(turn, normal[i]), normal[i]);
                }
            }
            if any {
                shapes.push(
                    Driver::Face(channel),
                    shift.into_iter(),
                    turned.into_iter(),
                    at.len(),
                    data,
                );
            }
        }
        shapes
    }
}

impl Shapes {
    pub(super) fn none() -> Self {
        Self {
            targets: Vec::new(),
            channels: Vec::new(),
        }
    }

    /// Shapes of the points that a mesh draws, in the order of `from`.
    pub(super) fn of(bends: &[Bend], from: &[usize], data: &mut Buffer) -> Self {
        let mut shapes = Self::none();
        for b in bends {
            if from.iter().any(|&i| b.moves(i)) {
                shapes.push(
                    b.driver.clone(),
                    from.iter().map(|&i| b.shift[i]),
                    from.iter().map(|&i| b.turned[i]),
                    from.len(),
                    data,
                );
            }
        }
        shapes
    }

    /// The fold is independent of the facial action channels, including
    /// on a clip that moves nothing except the eyeballs.
    pub(super) fn fold(
        lift: &super::lake::Lift,
        body: &Body,
        part: &Part,
        mapped: &[Point],
        from: &[usize],
        data: &mut Buffer,
    ) -> Self {
        let high = super::lake::over_dome(body, part);
        let rest = normals(mapped, &part.faces);
        let turned = normals(&high, &part.faces);
        let mut shapes = Self::none();
        shapes.push(
            Driver::Fold(lift.clone()),
            from.iter().map(|&i| sub(high[i], mapped[i])),
            from.iter().map(|&i| sub(turned[i], rest[i])),
            from.len(),
            data,
        );
        shapes
    }

    fn push(
        &mut self,
        channel: Driver,
        shift_mm: impl Iterator<Item = Point>,
        turned: impl Iterator<Item = Point>,
        count: usize,
        data: &mut Buffer,
    ) {
        let position = data.sparse_delta(shift_mm.map(|d| mul(d, 0.001)), count, true);
        let normal = data.sparse_delta(turned, count, false);
        self.targets
            .push(json!({"POSITION":position,"NORMAL":normal}));
        self.channels.push(channel);
    }

    /// Attach the shapes to the first primitive of a mesh, with the strengths of the first
    /// sample. A clip animates them on the node that draws the mesh.
    pub(super) fn attach(
        &self,
        doc: &mut Value,
        [node, mesh]: [usize; 2],
        samples: &[Sample],
        data: &mut Buffer,
    ) {
        if self.channels.is_empty() {
            return;
        }
        let at = |(i, s): (usize, &Sample)| {
            self.channels
                .iter()
                .map(|c| c.weight(i, s))
                .collect::<Vec<_>>()
        };
        let names: Vec<_> = self.channels.iter().map(Driver::name).collect();
        let mesh = &mut doc["meshes"][mesh];
        mesh["primitives"][0]["targets"] = json!(self.targets);
        mesh["extras"]["targetNames"] = json!(names);
        let rows: Vec<_> = samples.iter().enumerate().map(at).collect();
        mesh["weights"] = json!(rows[0]);
        if rows.windows(2).any(|w| w[0] != w[1]) {
            let output = data.floats(
                rows.into_iter().flatten().map(|w| [w]),
                "SCALAR",
                false,
                false,
            );
            extra_channel(doc, node, "weights", output);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, Pose, math::dist, parse, portrait::pack};

    /// A flat sheet with one very thin triangle in the middle, whose free corner is 5 um from the
    /// opposite side.
    fn sheet() -> (Vec<Point>, Vec<[u32; 3]>) {
        let points = vec![
            [0., 0., 0.],
            [1., 0., 0.],
            [0.5, 0.005, 0.],
            [0.5, 1., 0.],
            [0.5, -1., 0.],
        ];
        let faces = vec![[0, 1, 2], [0, 2, 3], [2, 1, 3], [1, 0, 4]];
        (points, faces)
    }

    #[test]
    fn lining_can_turn_between_two_sound_knots() {
        // Include a lining fold below the smoothing cut-off. The endpoints
        // agree on the winding even if the interpolation passes through zero.
        for (height_mm, rise_mm) in [(0.05, 0.44), (0.005, 0.044)] {
            let (mut points, faces) = sheet();
            points[2][1] = height_mm;
            let half = vec![[0.; 3]; points.len()];
            let mut full = half.clone();
            full[1][1] = rise_mm;
            full[2][0] = -0.45;
            let count = |shift: &[Point], t| {
                let here: Vec<_> = shift.iter().map(|&d| mul(d, t)).collect();
                turned(&after(&points, &here), &faces)
            };
            assert_eq!(count(&full, 0.), 0);
            assert_eq!(count(&full, 1.), 0);
            assert_eq!(count(&full, 0.52), 1);
            let sound = sound_faces(&points, &normals(&points, &faces), &faces);
            assert!(sound.contains(&faces[0]));
            turn_lining(&points, &faces, &sound, &half, &mut full);
            for t in [0., 0.28, 0.52, 0.68, 1.] {
                assert_eq!(count(&full, t), 0);
            }
            for i in [0, 3, 4] {
                assert_eq!(full[i], [0.; 3]);
            }
        }
    }

    fn after(points: &[Point], shift: &[Point]) -> Vec<Point> {
        points.iter().zip(shift).map(|(&p, &d)| add(p, d)).collect()
    }

    fn turned(points: &[Point], faces: &[[u32; 3]]) -> usize {
        let up = |f: &&[u32; 3]| {
            let [a, b, c] = f.map(|i| points[i as usize]);
            cross(sub(b, a), sub(c, a))[2] < 0.
        };
        faces.iter().filter(up).count()
    }

    #[test]
    fn thin_triangles_go_along_instead_of_turning() {
        let (points, faces) = sheet();
        // The corner is pushed down through the side across from it.
        let push = vec![[0.; 3], [0.; 3], [0., -0.02, 0.], [0.; 3], [0.; 3]];
        assert_eq!(turned(&after(&points, &push), &faces), 1);
        let mut shift = push.clone();
        let sound = sound_faces(&points, &normals(&points, &faces), &faces);
        assert!(height(&points, &faces[0]) < 0.03 && sound.contains(&faces[0]));
        support_folds(&points, &faces, &sound, &mut shift, [0.; 3], 0., |_| 0.);
        assert_eq!(turned(&after(&points, &shift), &faces), 0);
        // Points that the shape leaves alone stay.
        assert!([0, 1, 3, 4].iter().all(|&i| shift[i] == [0.; 3]));
        // A shape that turns nothing is not touched.
        let easy = vec![[0.2, 0.1, 0.]; 5];
        let mut shift = easy.clone();
        support_folds(&points, &faces, &faces, &mut shift, [0.; 3], 0., |_| 0.);
        assert_eq!(shift, easy);
    }

    #[test]
    fn a_sound_corner_can_turn_only_after_the_jaw_moves() {
        let (_, faces) = sheet();
        let points = [
            [0., 0., 0.],
            [4., 0., 0.],
            [2., 1., 0.],
            [2., 4., 0.],
            [2., -4., 0.],
        ];
        assert!(faces.iter().all(|f| height(&points, f) > 0.5));
        let hinge = [0., 0., -4.];
        let weight = |i: usize| if i == 2 { 0.6 } else { 0. };
        let open = 32_f64;
        let turn = axis([1., 0., 0.], open);
        let carried = |p: Point| {
            let arm = sub(p, hinge);
            mul(sub(rot(turn, arm), arm), weight(2))
        };
        let folds = |shift: &[Point]| {
            let mut posed = after(&points, shift);
            posed[2] = add(posed[2], carried(posed[2]));
            turned(&posed, &faces)
        };
        let mut shift = vec![[0.; 3]; points.len()];
        shift[2] = Fit::before_jaw(
            weight(2),
            open.to_radians().sin_cos(),
            sub([0., -1.1, 0.], carried(points[2])),
        );
        assert_eq!(turned(&after(&points, &shift), &faces), 0);
        assert_eq!(folds(&shift), 1);
        support_folds(&points, &faces, &faces, &mut shift, hinge, open, weight);
        assert_eq!(folds(&shift), 0);
        assert!([0, 1, 3, 4].iter().all(|&i| shift[i] == [0.; 3]));
    }

    #[test]
    fn the_seal_can_cancel_different_jaw_weights_on_one_thin_triangle() {
        let (points, faces) = sheet();
        let hinge = [0., 0., 1.];
        let weight = |i: usize| if i == 2 { 0.5 } else { 0. };
        for opening in [3_f64, 6., 16., 32.] {
            let rotation = axis([1., 0., 0.], opening);
            let angle = opening.to_radians().sin_cos();
            let arm = sub(points[2], hinge);
            let carried = mul(sub(rot(rotation, arm), arm), weight(2));
            let mut shift = vec![[0.; 3]; points.len()];
            shift[2] = Fit::before_jaw(weight(2), angle, mul(carried, -1.));
            let saved = shift.clone();
            support_folds(&points, &faces, &faces, &mut shift, hinge, opening, weight);
            assert_eq!(shift, saved);
            let moved = add(arm, shift[2]);
            let total = add(shift[2], mul(sub(rot(rotation, moved), moved), weight(2)));
            assert!(dot(total, total) < 1e-24);
            // A real fold after skinning still needs a correction.
            shift[2] = add(shift[2], Fit::before_jaw(weight(2), angle, [0., -0.02, 0.]));
            support_folds(&points, &faces, &faces, &mut shift, hinge, opening, weight);
            let moved = add(arm, shift[2]);
            shift[2] = add(shift[2], mul(sub(rot(rotation, moved), moved), weight(2)));
            assert_eq!(turned(&after(&points, &shift), &faces), 0);
            assert!([0, 1, 3, 4].iter().all(|&i| shift[i] == [0.; 3]));
        }
    }

    #[test]
    fn a_shape_is_evened_out_where_it_folds() {
        let (mut points, faces) = sheet();
        points[2][1] = 0.3;
        let push = vec![[0.; 3], [0.; 3], [0., -0.35, 0.], [0.; 3], [0.; 3]];
        assert_eq!(turned(&after(&points, &push), &faces), 1);
        let mut shift = push.clone();
        even(&points, &faces, &faces, &mut shift, |_, p| p);
        assert_eq!(turned(&after(&points, &shift), &faces), 0);
        let easy = vec![[0.2, 0.1, 0.]; 5];
        let mut shift = easy.clone();
        even(&points, &faces, &faces, &mut shift, |_, p| p);
        assert_eq!(shift, easy);
    }

    fn document(glb: &[u8]) -> Value {
        let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        serde_json::from_slice(&glb[20..20 + length]).unwrap()
    }

    fn shown(body: &Body, set: &[&str]) -> Vec<Sample> {
        let mut pose = Pose::default();
        for text in set {
            pose.express(text).unwrap();
        }
        let frame = body.pose(&pose).unwrap();
        vec![Sample { time_s: 0., frame }]
    }

    #[test]
    fn wet_rings_turn_with_their_centres_without_flattening() {
        // Three circular rings with a tight bend at the middle station.
        let moved = [[1., 1., 0.], [2., 2., 0.], [2., 3., 1.]];
        let mut points = Vec::new();
        let mut shift = Vec::new();
        for (i, centre) in moved.iter().enumerate() {
            for k in 0..WET_RING {
                let angle = std::f64::consts::TAU * k as f64 / WET_RING as f64;
                points.push([i as f64, angle.cos() * 0.1, angle.sin() * 0.1]);
                shift.push(sub(*centre, [i as f64, 0., 0.]));
            }
        }
        turn_rings(&points, &mut shift);
        let posed = after(&points, &shift);
        for (i, ring) in posed.as_chunks::<WET_RING>().0.iter().enumerate() {
            let tangent = sub(moved[(i + 1).min(2)], moved[i.saturating_sub(1)]);
            let centre = mul(
                ring.iter().copied().fold([0.; 3], add),
                1. / WET_RING as f64,
            );
            assert!(dist(centre, moved[i]) < 1e-12);
            for &p in ring {
                assert!((dist(centre, p) - 0.1).abs() < 1e-12);
                assert!(dot(tangent, sub(p, centre)).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn each_wet_station_belongs_to_one_compact_ring() {
        let mut edges = 0;
        let parts = pack::parts().unwrap();
        let face = &parts[2];
        for part in parts {
            if part.rim.is_empty() {
                continue;
            }
            edges += 1;
            assert_eq!(part.rim.len(), 60);
            assert_eq!(part.rest_mm.len(), 60 * WET_RING);
            let (rings, tail) = part.rest_mm.as_chunks::<WET_RING>();
            assert!(tail.is_empty());
            for (ring, c) in rings.iter().zip(&part.rim) {
                let mean = mul(
                    ring.iter().copied().fold([0.; 3], add),
                    1. / WET_RING as f64,
                );
                let offset = dist(c.at(&face.rest_mm), mean);
                assert!(offset <= 0.1, "{}: {offset} mm", part.sections[0].name);
                // Larger sweep radius 0.146 mm plus packing to the nearest micrometre.
                assert!(ring.iter().all(|&p| dist(p, mean) < 0.148));
            }
        }
        assert_eq!(edges, 4);
    }

    #[test]
    fn an_export_has_the_shapes_that_it_uses_and_no_others() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let rest = body.portrait_glb(&shown(&body, &[])).unwrap();
        // An action without strength writes the very same file.
        assert!(rest == body.portrait_glb(&shown(&body, &["pucker=0"])).unwrap());
        let of = |doc: &Value, name: &str| -> Option<(usize, Vec<String>)> {
            let mut meshes = doc["meshes"].as_array().unwrap().iter();
            let mesh = meshes.find(|m| m["name"] == name)?;
            let points = mesh["primitives"][0]["attributes"]["POSITION"]
                .as_u64()
                .unwrap();
            let points = doc["accessors"][points as usize]["count"].as_u64().unwrap();
            let names = mesh["extras"]["targetNames"].as_array();
            let names = names
                .into_iter()
                .flatten()
                .map(|n| n.as_str().unwrap().to_owned());
            Some((points as usize, names.collect()))
        };
        let still = document(&rest);
        assert!(of(&still, "face").unwrap().1.is_empty());
        assert!(of(&still, "face_moving_left").is_none() && of(&still, "brows").is_none());

        let winking = |text| document(&body.portrait_glb(&shown(&body, &[text])).unwrap());
        // A lid that is all the way down has no use for the shape of the middle.
        let shut = winking("left.lid_close=1");
        assert_eq!(of(&shut, "face_moving_left").unwrap().1, ["left.lid_close"]);
        let wink = winking("left.lid_close=0.7");
        let shut = ["left.lid_close.half", "left.lid_close"]
            .map(String::from)
            .to_vec();
        assert_eq!(of(&wink, "face_moving_left").unwrap().1, shut);
        assert!(of(&wink, "face_moving_right").is_none());
        assert!(of(&wink, "face").unwrap().1.is_empty());
        assert_eq!(of(&wink, "film_L").unwrap().1, shut);
        assert!(of(&wink, "film_R").unwrap().1.is_empty());

        // Every action at once has to stay within what a viewer takes for one mesh.
        const MOST: usize = 1 << 24;
        let all: Vec<_> = crate::face_actions()
            .iter()
            .map(|a| format!("{}=0.3", a.name))
            .collect();
        let all: Vec<_> = all.iter().map(String::as_str).collect();
        let mut samples = shown(&body, &all);
        let mut open = Pose::default();
        open.edit("jaw=5").unwrap();
        open.express("lip_seal=0.5").unwrap();
        let frame = body.pose(&open).unwrap();
        samples.push(Sample { time_s: 1., frame });
        let doc = document(&body.portrait_glb(&samples).unwrap());
        for name in ["face", "face_moving_left", "face_moving_right", "brows"] {
            let (points, shapes) = of(&doc, name).unwrap();
            // Attributes of a point take at most 24 numbers, each shape a shift and a normal.
            assert!(
                points * (24 + 6 * shapes.len()) < MOST,
                "{name}: {points} x {}",
                shapes.len()
            );
        }
    }

    /// The same action on the other side does the same to the other side of the face.
    #[test]
    fn both_sides_move_alike() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let face = &pack::parts().unwrap()[2];
        let mapped = super::super::mesh::fitted(&body, face);
        let all: Vec<_> = crate::face_actions()
            .iter()
            .filter(|a| a.name.contains('.'))
            .map(|a| format!("{}=1", a.name))
            .collect();
        let all: Vec<_> = all.iter().map(String::as_str).collect();
        let samples = shown(&body, &all);
        let acting = Acting::new(&body, face, &samples).unwrap();
        let mut most = BTreeMap::new();
        for bend in acting.bends(face, &mapped) {
            let Driver::Face(channel) = bend.driver else {
                continue;
            };
            let side = channel.side();
            let name = channel.name();
            let far = bend.shift.iter().zip(&face.rest_mm);
            for (&d, p) in far {
                // Lips are one piece, so one side takes a little of the other along.
                let size = dist(d, [0.; 3]);
                assert!(size == 0. || p[0] * side > -27., "{name} {p:?} {d:?}");
                let peak: &mut f64 = most.entry(name.clone()).or_default();
                *peak = peak.max(size);
            }
        }
        for (name, left) in most.iter().filter(|(k, _)| k.starts_with("left.")) {
            let right = most[&name.replace("left.", "right.")];
            assert!((left - right).abs() < 0.25 * left, "{name} {left} {right}");
        }
    }
}
