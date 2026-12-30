//! Reaching forward turns the arm through more than a right angle against the chest, and blending
//! two positions of the skin cuts across that turn. At three elevations let the skin between chest
//! and arm go around the shoulder instead. Muscle fills the hollow that this leaves above the arm,
//! squeezed skin spreads along the fold, and the bone of the arm stays covered. Pull each
//! displacement back through the skinning transform for glTF and native use.
use super::Pair;
use crate::{
    Body, Frame, Influence, Point, Side,
    basis::Region,
    math::{Q, add, arc, axis, compose, cross, dist, dot, length, mix, mul, rot, sub, unit},
    rig::{collar, inverse},
    shape::smooth,
};
use std::ops::Range;

/// Elevations of the arm at which the skin is fitted, in degrees.
pub(super) const REACH: [f64; 3] = [100., 126., 150.];
const OUT_DEG: f64 = 6.;
/// The top of the left arm bone of the drawn body, seen from its shoulder joint, in metres. Then
/// how thick bone and flesh are around that point and around the shaft, and how far down it counts.
const TOP: Point = [0.0096, 0., -0.0079];
const THICK: [f64; 2] = [0.0315, 0.0192];
const SHAFT: f64 = 0.17;
pub(super) const DOWN: Point = [0., 0., -1.];
const BASIS: [Point; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];

pub(super) fn direction(body: &Body, joint: usize) -> Point {
    unit(sub(
        body.joints[joint + 2].head_m,
        body.joints[joint].head_m,
    ))
}

pub(super) fn weights(body: &Body, frame: &Frame, joint: usize) -> [f64; REACH.len()] {
    // Measure the upper arm in chest space, independent of arm twist,
    // backbone flexion and the placement of the whole body.
    let local = compose(frame.local[joint - 2], frame.local[joint]);
    let [x, y, z] = rot(local, direction(body, joint));
    let lift = (-y).atan2(-z).to_degrees();
    let out = x.abs().min(1.).asin().to_degrees();
    let gain = smooth(out, 55., 20.) * smooth(-y, 0., 0.08);
    let mut previous = 30.;
    let knots = REACH.map(|angle| {
        // Avoid exporting an extra target for round-off at a shared knot.
        let t = if lift <= previous + 1e-12 {
            0.
        } else if lift >= angle - 1e-12 {
            1.
        } else {
            (lift - previous) / (angle - previous)
        };
        previous = angle;
        // What blending cuts off grows faster than the angle.
        gain * if angle == REACH[0] { t.powf(1.3) } else { t }
    });
    std::array::from_fn(|k| knots[k] - knots.get(k + 1).unwrap_or(&0.))
}

/// The clavicle can rise without forward flexion. Measure the slope of
/// its local transverse axis so limb twist and spinal posture drop out.
pub(super) fn collar_weights(frame: &Frame, side: Side) -> [f64; REACH.len()] {
    let [x, y, z] = rot(frame.local[side.arm() - 2], [side.sign(), 0., 0.]);
    let tilt = z.atan2(x.hypot(y)).to_degrees();
    // Leave the small ride of the shoulder in quiet breathing alone.
    let mut previous = 2.5;
    let knots = REACH.map(|lift| {
        let (angle, _) = collar(lift.hypot(OUT_DEG));
        let weight = if tilt <= previous + 1e-12 {
            0.
        } else if tilt >= angle - 1e-12 {
            1.
        } else {
            (tilt - previous) / (angle - previous)
        };
        previous = angle;
        weight
    });
    std::array::from_fn(|k| knots[k] - knots.get(k + 1).unwrap_or(&0.))
}

/// The shift before skinning that becomes `shift` after it. `columns` hold the blended turn.
fn pull_back([a, b, c]: [Point; 3], shift: Point) -> Point {
    let det = dot(a, cross(b, c));
    [cross(b, c), cross(c, a), cross(a, b)].map(|v| dot(shift, v) / det)
}

/// Chest-to-clavicle inverse and upper arm rotation for a reach knot.
pub(crate) fn reference(body: &Body, side: Side, key: usize) -> (Q, Q) {
    let joint = side.arm();
    let lift = REACH[key];
    let (shrug, _) = collar(lift.hypot(OUT_DEG));
    let lateral = [0., -side.sign(), 0.];
    let rest = inverse(axis(lateral, shrug));
    let upper = compose(axis(BASIS[0], -lift), axis(lateral, OUT_DEG));
    let relative = compose(compose(rest, upper), arc(direction(body, joint), DOWN));
    (rest, relative)
}

pub(super) struct Sample {
    pub(super) index: usize,
    columns: [Point; 3],
    /// Where blending puts the point and where it should go, seen from the shoulder.
    pub(super) blended: Point,
    pub(super) point: Point,
    /// Parts of the skin that the collarbone and the arm hold.
    clavicle: f64,
    pub(super) held: f64,
}

impl Sample {
    /// What a range of joints holds of one point.
    pub(super) fn part(row: &Influence, of: Range<usize>) -> f64 {
        (row.joints.iter().zip(row.weights))
            .filter(|(j, _)| of.contains(&usize::from(**j)))
            .map(|(_, w)| w)
            .sum()
    }

    /// A point that stays, but for the share that takes a turn about the origin.
    pub(super) fn between(index: usize, p: Point, (turn, share): (Q, f64), point: Point) -> Self {
        Self::blend(index, p, share, |v| mix(v, rot(turn, v), share), point)
    }

    /// A linear combination of rotations about the same joint.
    pub(super) fn blend(
        index: usize,
        p: Point,
        share: f64,
        transform: impl Fn(Point) -> Point,
        point: Point,
    ) -> Self {
        Self {
            index,
            columns: BASIS.map(&transform),
            blended: transform(p),
            point,
            clavicle: 0.,
            held: share,
        }
    }
}

/// One neighbour of a sample, its part in the mean of all and the length of the edge.
pub(super) type Link = (usize, f64, f64);

/// Which way is out at each point of the skin.
pub(super) fn outward(
    faces: &[[usize; 3]],
    count: usize,
    at: impl Fn(usize) -> Point,
) -> Vec<Point> {
    let mut out = vec![[0.; 3]; count];
    for face in faces {
        let [a, b, c] = face.map(&at);
        let n = cross(sub(b, a), sub(c, a));
        for &i in face {
            out[i] = add(out[i], n);
        }
    }
    for n in out.iter_mut().filter(|n| length(**n) > 0.) {
        *n = unit(*n);
    }
    out
}

/// The upper part of the arm bone with the flesh on it, seen from the shoulder joint.
struct Bone {
    top: Point,
    way: Point,
    size: f64,
}

impl Bone {
    fn at_rest(body: &Body, side: Side) -> Self {
        let joint = side.arm();
        let drawn = |j: usize| body.basis.joints[j].head_m;
        let bone = sub(drawn(joint + 2), drawn(joint));
        let way = direction(body, joint);
        let size = dist(body.joints[joint + 2].head_m, body.joints[joint].head_m) / length(bone);
        let [x, y, z] = TOP;
        let top = mul(rot(arc(unit(bone), way), [side.sign() * x, y, z]), size);
        Self { top, way, size }
    }

    fn turned(&self, by: Q) -> Self {
        let [top, way] = [self.top, self.way].map(|v| rot(by, v));
        Self { top, way, ..*self }
    }

    /// How far along the bone a point lies, and the way to it from the middle of the bone.
    fn away(&self, p: Point) -> (f64, Point) {
        let from = sub(p, self.top);
        let along = dot(from, self.way).clamp(0., SHAFT * self.size);
        (along, sub(from, mul(self.way, along)))
    }

    /// How far a point must go along `n` until the bone lies `rest` or its thickness below it.
    fn need(&self, p: Point, n: Point, rest: f64) -> f64 {
        let (along, away) = self.away(p);
        let thick = THICK[0] + (THICK[1] - THICK[0]) * smooth(along, 0., 0.06 * self.size);
        let thick = (thick * self.size).min(rest);
        let beside = 0. < along && along < SHAFT * self.size;
        let n = if beside {
            sub(n, mul(self.way, dot(n, self.way)))
        } else {
            n
        };
        let (a, b, c) = (dot(n, n), dot(away, n), dot(away, away) - thick * thick);
        let root = b * b - a * c;
        if a <= 0.05 || root <= 0. {
            return 0.;
        }
        // Skin farther off faces the bone from the other side of the armpit.
        let far = (root.sqrt() - b) / a;
        if (0. ..0.045 * self.size).contains(&far) {
            far
        } else {
            0.
        }
    }
}

/// Let shared skin settle between arm and chest. `Fill` raises hollows and leaves what bulges, as
/// muscle does. `Even` evens out only what is squeezed.
#[derive(Clone, Copy, PartialEq)]
enum Settle {
    Fill,
    Even,
}

/// Take in three rows around the points that count, and blur the edge.
fn widen(mut rate: Vec<f64>, rings: &[Vec<Link>]) -> Vec<f64> {
    for step in 0..7 {
        let last = rate.clone();
        for (i, ring) in rings.iter().enumerate() {
            rate[i] = if step < 3 {
                (ring.iter()).fold(last[i], |most, &(j, ..)| most.max(0.8 * last[j]))
            } else {
                0.5 * last[i] + 0.5 * ring.iter().map(|&(j, part, _)| part * last[j]).sum::<f64>()
            };
        }
    }
    rate
}

fn settle(samples: &mut [Sample], rings: &[Vec<Link>], faces: &[[usize; 3]], how: Settle) {
    let mut rate = match how {
        Settle::Fill => {
            let any = rings.iter().map(|r| f64::from(!r.is_empty()));
            widen(any.collect(), rings)
        }
        Settle::Even => squeezed(samples, rings, 1.05, 0.7),
    };
    // The arm itself keeps its shape.
    for (rate, sample) in rate.iter_mut().zip(&*samples) {
        *rate *= smooth(sample.held, 1., 0.7);
    }
    let mut out = vec![[0.; 3]; samples.len()];
    let passes = if how == Settle::Fill { 70 } else { 120 };
    for pass in 0..passes {
        if how == Settle::Fill && pass % 5 == 0 {
            out = outward(faces, samples.len(), |i| samples[i].point);
        }
        for (i, ring) in rings.iter().enumerate().filter(|(i, _)| rate[*i] > 0.) {
            let middle = (ring.iter()).fold([0.; 3], |sum, &(j, part, _)| {
                add(sum, mul(samples[j].point, part))
            });
            let mut step = mul(sub(middle, samples[i].point), rate[i]);
            if how == Settle::Fill {
                step = sub(step, mul(out[i], dot(step, out[i]).min(0.)));
            }
            samples[i].point = add(samples[i].point, step);
        }
    }
}

/// Where edges are shorter than at rest, from 0 at one part of their length to 1 at the other.
fn squeezed(samples: &[Sample], rings: &[Vec<Link>], from: f64, to: f64) -> Vec<f64> {
    let rate = rings.iter().enumerate().map(|(i, ring)| {
        (ring.iter())
            .map(|&(j, _, size)| dist(samples[i].point, samples[j].point) / size)
            .fold(0., |most, stretch| {
                f64::max(most, smooth(stretch, from, to))
            })
    });
    widen(rate.collect(), rings)
}

/// Average a displacement or normal with its one-ring neighbours.
/// Read the previous pass throughout, independent of traversal order.
fn soften(
    mut values: Vec<Point>,
    rings: &[Vec<Link>],
    inner: &[usize],
    passes: usize,
) -> Vec<Point> {
    let mut old = values.clone();
    for _ in 0..passes {
        std::mem::swap(&mut old, &mut values);
        for &i in inner {
            let near = rings[i]
                .iter()
                .fold([0.; 3], |sum, &(j, part, _)| add(sum, mul(old[j], part)));
            values[i] = mul(add(old[i], near), 0.5);
        }
    }
    values
}

/// Keep skin over the shoulder girdle as the clavicle turns against the trunk.
/// `point` locates the patch on the drawn body. Measure its motion in fitted
/// metres relative to the clavicle, including where the arm has no weight.
fn girdle_shift(point: Point, held: f64, delta: Point, axis: Point, size: f64) -> Point {
    let distance = crate::atlas::shoulder_distance(point);
    let normal = dot(delta, axis);
    let cap = 0.018 * size;
    let shift = if normal > 0. {
        // Blending cuts across the turn. Replace the lost cover at the
        // shallow landmarks, tapering into the arm and the chest.
        // On short upper arms the same turn draws a larger fraction of
        // the upper back along with the shoulder. Widen the supported
        // strip in the drawn coordinates as the arm shortens.
        let fringe = 0.005 * smooth(size, 0.9, 0.6);
        let support = smooth(distance - fringe, 0.049, 0.026) * smooth(held, 0.46, 0.12);
        support * (cap * (1.25 * normal / cap).tanh())
    } else {
        // Where the same blend pushed the skin *out*, let the surrounding
        // tissue yield. Leave the bony ridge and the arm itself alone.
        let give = smooth(distance, 0.14, 0.025)
            * smooth(held, 0.45, 0.07)
            * smooth(distance, 0.040, 0.055);
        give * (cap * (normal / cap).tanh())
    };
    // Skin slides over the ridge between nape and shoulder. Let it
    // follow a third of the clavicle's motion there, including the
    // tangential part. Fade out at the spine, neck and shoulder cap.
    let [x, y, z] = point;
    let ridge = smooth(y, -0.008, 0.024)
        * smooth(z, 1.428, 1.485)
        * smooth(z, 1.59, 1.544)
        * smooth(x.abs(), 0.035, 0.077)
        * smooth(x.abs(), 0.171, 0.13)
        * smooth(held, 0.26, 0.02);
    mix(mul(axis, shift), delta, ridge / 3.)
}

#[derive(Clone, Copy)]
enum Support {
    Collar,
    Arm,
}

/// Skin around a joint at a reference position.
pub(super) struct Patch {
    pub(super) samples: Vec<Sample>,
    slot: Vec<usize>,
}

impl Patch {
    pub(super) fn new(body: &Body, side: Side, (rest, relative): (Q, Q)) -> Self {
        let joint = side.arm();
        let shoulder = body.joints[joint].head_m;
        let offset = sub(shoulder, body.joints[joint - 2].head_m);
        let arm = BASIS.map(|v| rot(relative, v));
        let torso = BASIS.map(|v| rot(rest, v));
        let origin = sub(rot(rest, offset), offset);
        Self::gather(body, |i, row| {
            if !matches!(body.basis.regions[i], Region::Arm | Region::Body)
                || body.basis.points[i][0] * side.sign() <= 0.
            {
                return None;
            }
            // The elbow stays straight on the reference bend. Account for the
            // trunk, which the clavicle turns against.
            let clavicle = Sample::part(row, joint - 2..joint - 1);
            let held = Sample::part(row, joint..joint + 24);
            let blend = |v, a, t| {
                let root = 1. - clavicle - held;
                add(mul(v, clavicle), add(mul(a, held), mul(t, root)))
            };
            let p = sub(body.vertices[i], shoulder);
            let blended = blend(p, rot(relative, p), add(rot(rest, p), origin));
            Some(Sample {
                index: i,
                columns: std::array::from_fn(|k| blend(BASIS[k], arm[k], torso[k])),
                blended,
                point: blended,
                clavicle,
                held,
            })
        })
    }

    /// Take the points of the skin for which there is a sample.
    pub(super) fn gather(body: &Body, make: impl Fn(usize, &Influence) -> Option<Sample>) -> Self {
        let mut samples = Vec::new();
        let mut slot = vec![usize::MAX; body.vertices.len()];
        for (i, row) in body.skin().iter().enumerate() {
            if let Some(sample) = make(i, row) {
                slot[i] = samples.len();
                samples.push(sample);
            }
        }
        Self { samples, slot }
    }

    pub(super) fn squeezed(&self, rings: &[Vec<Link>], from: f64, to: f64) -> Vec<f64> {
        squeezed(&self.samples, rings, from, to)
    }

    /// The neighbours of every wanted point, and the triangles that hold one.
    pub(super) fn links(
        &self,
        body: &Body,
        wanted: impl Fn(&Sample) -> bool,
    ) -> (Vec<Vec<Link>>, Vec<[usize; 3]>) {
        let wanted: Vec<_> = self.samples.iter().map(wanted).collect();
        let mut rings = vec![Vec::new(); wanted.len()];
        let mut faces = Vec::new();
        for face in body.triangles() {
            let face @ [a, b, c] = face.map(|i| self.slot[i as usize]);
            if face.contains(&usize::MAX) || !face.into_iter().any(|i| wanted[i]) {
                continue;
            }
            faces.push(face);
            // Every edge has two faces. Each of them names one of its two directions.
            for (i, j) in [(a, b), (b, c), (c, a)] {
                if wanted[i] {
                    let [p, q] = [i, j].map(|i| body.vertices[self.samples[i].index]);
                    let size = dist(p, q).max(5e-4);
                    rings[i].push((j, 1. / size, size));
                }
            }
        }
        for ring in &mut rings {
            let total: f64 = ring.iter().map(|&(_, pull, _)| pull).sum();
            ring.iter_mut().for_each(|(_, pull, _)| *pull /= total);
        }
        (rings, faces)
    }

    /// Settled skin still sinks into the arm bone on top of a reaching shoulder. Lift it out along
    /// its normals, with the skin around it, as the muscle over the bone does.
    fn raise(&mut self, body: &Body, side: Side, relative: Q) {
        let rest = Bone::at_rest(body, side);
        let bone = rest.turned(relative);
        let shoulder = body.joints[side.arm()].head_m;
        let bound: Vec<_> = (self.samples.iter())
            .map(|s| sub(body.vertices[s.index], shoulder))
            .collect();
        let reach = 0.36 * rest.size;
        let (rings, faces) = self.links(body, |s| dist(body.vertices[s.index], shoulder) < reach);
        let count = self.samples.len();
        // Only skin that covers the bone at rest, and the more the arm holds it.
        let (cover, share): (Vec<_>, Vec<_>) = (outward(&faces, count, |i| bound[i]).iter())
            .zip(&bound)
            .zip(&self.samples)
            .map(|((&n, &p), s)| {
                let (_, away) = rest.away(p);
                let far = length(away);
                // The top of the armpit looks down, away from what a raised arm uncovers.
                let facing =
                    smooth(dot(away, n) / far.max(1e-9), 0.1, 0.5) * smooth(n[2], -0.6, -0.2);
                (far, facing * smooth(s.held, 0.3, 0.6))
            })
            .unzip();
        let around = |ring: &[Link], values: &[f64]| -> f64 {
            ring.iter().map(|&(j, part, _)| part * values[j]).sum()
        };
        let inner: Vec<_> = (0..count).filter(|&i| !rings[i].is_empty()).collect();
        let mut done = vec![0.; count];
        for _ in 0..5 {
            let normal = outward(&faces, count, |i| self.samples[i].point);
            let mut out = soften(normal, &rings, &inner, 6);
            let mut lift = vec![0.; count];
            for &i in &inner {
                out[i] = unit(out[i]);
                if share[i] > 0. {
                    lift[i] = share[i] * bone.need(self.samples[i].point, out[i], cover[i]);
                }
            }
            for step in 0..14 {
                let last = lift.clone();
                for &i in &inner {
                    lift[i] = if step < 6 {
                        (rings[i].iter()).fold(last[i], |most, &(j, ..)| most.max(0.93 * last[j]))
                    } else {
                        0.5 * (last[i] + around(&rings[i], &last))
                    };
                }
            }
            for &i in &inner {
                let near = smooth(length(bound[i]) / rest.size, 0.3, 0.22);
                let go = (0.6 * near * lift[i]).min(0.032 * rest.size - done[i]);
                done[i] += go;
                self.samples[i].point = add(self.samples[i].point, mul(out[i], go));
            }
        }
    }

    fn cover(&mut self, body: &Body, side: Side, support: Support) {
        let rest = Bone::at_rest(body, side);
        let shoulder = body.joints[side.arm()].head_m;
        let bound: Vec<_> = self
            .samples
            .iter()
            .map(|s| sub(body.vertices[s.index], shoulder))
            .collect();
        let reach = 0.36 * rest.size;
        let (rings, faces) = self.links(body, |s| dist(body.vertices[s.index], shoulder) < reach);
        let inner: Vec<_> = (0..self.samples.len())
            .filter(|&i| !rings[i].is_empty())
            .collect();
        let count = self.samples.len();
        // A single face normal can change direction sharply along the
        // clavicle. Use the bisector of smoothed rest and posed normals.
        let rest_out = soften(outward(&faces, count, |i| bound[i]), &rings, &inner, 4);
        let now_out = soften(
            outward(&faces, count, |i| self.samples[i].point),
            &rings,
            &inner,
            6,
        );
        let mut correction = vec![[0.; 3]; count];
        for &i in &inner {
            let s = &self.samples[i];
            let axis = unit(add(unit(rest_out[i]), unit(now_out[i])));
            correction[i] = girdle_shift(
                body.basis.points[s.index],
                s.held,
                sub(bound[i], s.point),
                axis,
                rest.size,
            );
        }
        let correction = soften(correction, &rings, &inner, 4);
        for &i in &inner {
            let s = &mut self.samples[i];
            let [x, _, z] = body.basis.points[s.index];
            // Blend the two supports after diffusion, so neither the
            // arm nor the midline takes a step at the edge of its field.
            let blend = smooth(x.abs(), 0.05, 0.082);
            let share = match support {
                Support::Collar => 1. - blend,
                Support::Arm => blend,
            };
            let fade = smooth(z, 1.558, 1.518) * smooth(x.abs(), 0., 0.024) * smooth(z, 1.28, 1.39);
            let c = correction[i];
            let n = unit(now_out[i]);
            // Keep the head of the humerus covered even where the skin
            // over the scapula gives inward. Taper the deltoid into the
            // crease and down the upper arm in proportion to arm length.
            let inward = dot(c, n).min(0.);
            let retained = smooth(s.held, 0.04, 0.5);
            let c = sub(c, mul(n, retained * inward));
            let radius = length(bound[i]) / rest.size;
            let pad = smooth(radius, 0.12, 0.04) * retained * 0.00715 * rest.size;
            let fold = match support {
                Support::Collar => 0.,
                // A short arm carries the crease close to the joint.
                Support::Arm => {
                    smooth(rest.size, 0.85, 0.55)
                        * 0.0035
                        * rest.size
                        * smooth(s.held, 0., 0.19)
                        * smooth(radius, 0.12, 0.052)
                }
            };
            s.point = add(
                s.point,
                mul(add(mul(c, fade), mul(n, pad * fade + fold)), share),
            );
        }
    }

    pub(super) fn finish(self, rows: &mut Vec<(u32, Point)>) {
        for s in self.samples {
            let shift = sub(s.point, s.blended);
            if length(shift) > 1e-6 {
                rows.push((s.index as u32, pull_back(s.columns, shift)));
            }
        }
    }
}

/// The medial portion rides on the collar alone. Fit it in a pose
/// where the arm stays fixed relative to that bone.
pub(super) fn fit_collar(body: &Body, key: usize) -> Pair {
    let mut pair = Pair::default();
    for (side, rows) in [Side::Left, Side::Right].into_iter().zip(&mut pair.0) {
        let (rest, _) = reference(body, side, key);
        let mut patch = Patch::new(body, side, (rest, Q::identity()));
        patch.cover(body, side, Support::Collar);
        patch.finish(rows);
    }
    pair
}

pub(super) fn fit(body: &Body, key: usize) -> Pair {
    let mut pair = Pair::default();
    for (side, rows) in [Side::Left, Side::Right].into_iter().zip(&mut pair.0) {
        let shoulder = body.joints[side.arm()].head_m;
        let (rest, relative) = reference(body, side, key);
        let spin = [relative.x, relative.y, relative.z];
        let turn = 2. * relative.w.clamp(-1., 1.).acos().to_degrees();
        let mut patch = Patch::new(body, side, (rest, relative));
        for s in &mut patch.samples {
            let both = s.clavicle + s.held;
            // A trace of the arm reaches down the ribs. The field does not follow it there.
            let ease = smooth(s.held, 0.008, 0.03);
            if s.clavicle > 0. && ease > 0. {
                let p = sub(body.vertices[s.index], shoulder);
                let share = s.held / both;
                let curve = rot(axis(spin, share * turn), p);
                let chord = mix(p, rot(relative, p), share);
                s.point = add(s.point, mul(sub(curve, chord), both * ease));
            }
        }
        let (rings, faces) = patch.links(body, |s| (0.02..0.999).contains(&s.held));
        settle(&mut patch.samples, &rings, &faces, Settle::Fill);
        settle(&mut patch.samples, &rings, &faces, Settle::Even);
        patch.raise(body, side, relative);
        patch.cover(body, side, Support::Arm);
        patch.finish(rows);
    }
    pair
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Pose, parse};

    /// Area of the arm alone, cut square to the upper arm at a share of its length.
    fn section(body: &Body, skin: &[Point], heads: &[Point], side: Side, share: f64) -> f64 {
        let joint = side.arm();
        let bone = sub(heads[joint + 2], heads[joint]);
        let at = add(heads[joint], mul(bone, share));
        let own = |f: &[usize; 3]| {
            f.iter().all(|&i| {
                body.basis.regions[i] == Region::Arm && body.vertices[i][0] * side.sign() >= 0.
            })
        };
        super::super::elbow::section(
            (body.triangles().iter().map(|f| f.map(|i| i as usize)))
                .filter(own)
                .map(|f| f.map(|i| sub(skin[i], at))),
            unit(bone),
        )
    }

    #[test]
    fn an_arm_keeps_its_section_wherever_it_points() {
        const WAYS: [&[&str]; 9] = [
            &[],
            &["abduct=0"],
            &["shoulder=-35"],
            &["shoulder=55"],
            &["shoulder=100"],
            &["shoulder=150"],
            &["abduct=80"],
            &["abduct=150"],
            &["shoulder=60", "abduct=60", "arm_twist=30"],
        ];
        let check = |desc: &str| {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let rest: Vec<_> = b.joints.iter().map(|j| j.head_m).collect();
            for way in WAYS {
                let mut pose = Pose::preset("stand").unwrap();
                for (side, edit) in ["left", "right"]
                    .iter()
                    .flat_map(|s| way.iter().map(move |e| (s, e)))
                {
                    pose.edit(&format!("{side}.{edit}")).unwrap();
                }
                let frame = b.pose(&pose).unwrap();
                let skin = b.skin_frame(&frame).unwrap();
                for side in [Side::Left, Side::Right] {
                    for (share, off) in [(0.5, 0.1), (0.6, 0.04), (0.7, 0.04)] {
                        let kept = section(&b, &skin, frame.heads(), side, share)
                            / section(&b, &b.vertices, &rest, side, share);
                        assert!((kept - 1.).abs() < off, "{desc} {way:?} {share} {kept}");
                    }
                }
            }
        };
        std::thread::scope(|s| {
            for desc in [
                "28y man 180cm 78kg",
                "28y woman 175cm 50kg",
                "28y man 178cm 130kg",
                "28y man 178cm 78kg 8% body fat",
                "8y boy 128cm 26kg",
            ] {
                s.spawn(move || check(desc));
            }
        });
    }

    /// Blending alone cuts across the turn and draws the shoulder in. How much of its distance
    /// from the joint does the nearest tenth of the skin keep, with the fields and without?
    #[test]
    fn a_reaching_shoulder_stays_full() {
        let b = Body::fit(&parse("28y man 180cm 78kg").unwrap()).unwrap();
        for (key, angle) in REACH.into_iter().enumerate() {
            let mut pose = Pose::preset("stand").unwrap();
            pose.edit(&format!("left.shoulder={angle}")).unwrap();
            pose.edit(&format!("left.abduct={OUT_DEG}")).unwrap();
            let frame = b.pose(&pose).unwrap();
            let mut blended = frame.clone();
            // The fields follow the local turns. The skin follows the world ones.
            blended.local.fill(Q::identity());
            let moved = fit(&b, key);
            let [full, thin] = [&frame, &blended].map(|frame| {
                let skin = b.skin_frame(frame).unwrap();
                let mut kept: Vec<_> = (moved.0[0].iter().map(|&(i, _)| i as usize))
                    .filter(|&i| b.basis.regions[i] == Region::Arm)
                    .map(|i| {
                        dist(skin[i], frame.heads()[50]) / dist(b.vertices[i], b.joints[50].head_m)
                    })
                    .collect();
                assert!(kept.len() > 1000);
                kept.sort_by(f64::total_cmp);
                kept[kept.len() / 10]
            });
            println!("{angle} {full} {thin}");
            assert!(full > 0.7 && full > thin + 0.1, "{angle} {full} {thin}");
        }
    }

    /// The roof of the shoulder lies right under the skin. While the arm held part of that skin,
    /// it slid up to 27 mm off the bone of a man with his arm at 100 degrees in front. Toward the
    /// neck skin still slides over the collarbone, or it would fold there.
    #[test]
    fn skin_on_the_roof_of_the_shoulder_goes_along_with_it() {
        const SITES: [Point; 3] = [
            [0.178, -0.005, 1.508],
            [0.192, 0.019, 1.504],
            [0.175, 0.045, 1.496],
        ];
        let mut worst = 0f64;
        for who in [
            "28y man 180cm 78kg",
            "28y man 178cm 130kg",
            "8y boy 128cm 26kg",
        ] {
            let b = Body::fit(&parse(who).unwrap()).unwrap();
            let size = b.person.height_m / 1.8;
            for edits in [
                &["shoulder=60"][..],
                &["shoulder=100"],
                &["shoulder=150"],
                &["abduct=135"],
            ] {
                let mut pose = Pose::preset("stand").unwrap();
                for edit in edits {
                    pose.edit(&format!("left.{edit}")).unwrap();
                }
                let frame = b.pose(&pose).unwrap();
                let skin = b.skin_frame(&frame).unwrap();
                for site in SITES {
                    let near = |i: &usize| dist(b.basis.points[*i], site);
                    let i = (0..skin.len())
                        .min_by(|i, j| near(i).total_cmp(&near(j)))
                        .unwrap();
                    let slid = dist(skin[i], frame.transform(&b, 48, b.vertices[i])) / size;
                    println!("{who} {edits:?} {site:?} {slid}");
                    worst = f64::max(worst, slid);
                }
            }
        }
        assert!(worst < 0.006, "{worst}");
    }
}
