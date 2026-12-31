//! Bending the elbow. Blending two positions of the skin draws the joint in, so that the head of
//! the radius comes out in the crease, and at a full bend forearm and upper arm cut through each
//! other. At five angles let the skin turn about the hinge instead, keep each half of the arm on
//! its side of the plane that halves the bend, and let squeezed skin spread along the arm. Then
//! the arm widens where the bend presses flesh out of it, until it has its volume back.
pub(crate) mod contact;

use super::{
    Pair,
    shoulder::{DOWN, Patch, Sample, direction, outward},
};
use crate::{
    Body, Frame, Point, Side,
    basis::Region,
    math::{Q, add, arc, axis, compose, cross, dist, dot, length, mix, mul, rot, sub, unit},
    rig::inverse,
    shape::smooth,
};

/// Bends at which the skin is fitted, and the one from which it follows them, in degrees. The arm is drawn with a
/// bend of 7. When this began at 20, an arm hanging at 17 lost up to 6 percent of its section above the elbow.
pub(super) const BEND: [f64; 5] = [28., 70., 110., 128., 145.];
const START: f64 = 8.;
/// The skin this far from the hinge can move, in metres on a body of 1.8 m.
const REACH: f64 = 0.26;
/// How much of its way inward squeezed skin takes. All of it cost a heavy arm 1.3 litres at the
/// full bend.
const INWARD: f64 = 0.3;
/// The upper arm of the drawn body.
const LENGTH: f64 = 0.3196;

/// Sections every 20 mm from 240 mm below the hinge to 240 mm above it.
const STEP: f64 = 0.02;
const SECTIONS: usize = 25;
const MIDDLE: usize = SECTIONS / 2;
/// How far skin may widen in each of two rounds, before the volume of the arm sets the share of
/// it that is needed. Giving every section its whole area back made a bent elbow 1.6 times as
/// broad and a man's arm 0.23 litres larger, because skin also comes out behind the hinge.
const WIDEST: f64 = 1.4;

/// Area that a surface has in a plane through the origin.
pub(super) fn section(faces: impl Iterator<Item = [Point; 3]>, way: Point) -> f64 {
    area(faces, way, None)
}

/// Two arms of a deep bend can appear in a single closed section. Cut
/// at the plane halfway between them. Its intersection with the section
/// is a straight line. Taking the area about a point on that line makes
/// the straight closing segment contribute exactly zero.
fn area(
    faces: impl Iterator<Item = [Point; 3]>,
    way: Point,
    crease: Option<(Point, Point)>,
) -> f64 {
    let mut twice = 0.;
    for p in faces {
        let d = p.map(|v| dot(v, way));
        let mut ends = [None; 2];
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            if (d[i] > 0.) != (d[j] > 0.) {
                ends[usize::from(d[i] > 0.)] = Some(mix(p[i], p[j], d[i] / (d[i] - d[j])));
            }
        }
        let [Some(mut a), Some(mut b)] = ends else {
            continue;
        };
        if let Some((axis, origin)) = crease {
            a = sub(a, origin);
            b = sub(b, origin);
            let (x, y) = (dot(a, axis), dot(b, axis));
            if x < 0. && y < 0. {
                continue;
            }
            if x < 0. || y < 0. {
                let edge = mix(a, b, x / (x - y));
                if x < 0. {
                    a = edge;
                } else {
                    b = edge;
                }
            }
        }
        twice += dot(cross(a, b), way);
    }
    0.5 * twice.abs()
}

/// Coordinates relative to the cutting plane's centre on the bone.
fn partition(way: Point, other: Point, station: f64) -> Option<(Point, Point)> {
    let cosine = dot(way, other);
    if cosine <= -0.9 {
        return None;
    }
    let toward = sub(other, mul(way, cosine));
    Some((sub(way, other), mul(toward, station / (1. + cosine))))
}

/// The bend between upper arm and forearm. Turning the palm does not change it.
fn bend(body: &Body, frame: &Frame, joint: usize) -> f64 {
    let fore = rot(frame.local[joint + 2], direction(body, joint + 2));
    let upper = direction(body, joint);
    length(cross(upper, fore))
        .atan2(dot(upper, fore))
        .to_degrees()
}

pub(super) fn weights(body: &Body, frame: &Frame, joint: usize) -> [f64; BEND.len()] {
    let bend = bend(body, frame, joint);
    let mut previous = START;
    let knots = BEND.map(|angle| {
        // Avoid exporting an extra target for round-off at a shared knot.
        let t = if bend <= previous + 1e-9 {
            0.
        } else if bend >= angle - 1e-9 {
            1.
        } else {
            (bend - previous) / (angle - previous)
        };
        previous = angle;
        t
    });
    std::array::from_fn(|k| knots[k] - knots.get(k + 1).unwrap_or(&0.))
}

/// The turn of the elbow joint for one of the fitted bends, with the palm facing the thigh.
pub(crate) fn reference(body: &Body, side: Side, key: usize) -> Q {
    hinge(body, side, BEND[key])
}

fn hinge(body: &Body, side: Side, angle: f64) -> Q {
    let joint = side.arm();
    let lower = arc(direction(body, joint), DOWN);
    let fore = rot(lower, direction(body, joint + 2));
    let straight = compose(arc(fore, DOWN), lower);
    compose(
        inverse(lower),
        compose(axis([1., 0., 0.], -angle), straight),
    )
}

pub(super) fn fit(body: &Body, key: usize) -> Pair {
    let mut pair = Pair::default();
    for (side, rows) in [Side::Left, Side::Right].into_iter().zip(&mut pair.0) {
        let joint = side.arm();
        let head = |i: usize| body.joints[joint + i].head_m;
        let elbow = head(2);
        let size = dist(elbow, head(0)) / LENGTH;
        let turn = reference(body, side, key);
        let spin = unit([turn.x, turn.y, turn.z]);
        let angle = 2. * turn.w.clamp(-1., 1.).acos().to_degrees();
        let (up, fore) = (mul(direction(body, joint), -1.), direction(body, joint + 2));
        // The side of the crease.
        let front = {
            let v = unit(cross(spin, up));
            mul(v, -v[1].signum())
        };
        let bound = |i: usize| sub(body.vertices[i], elbow);
        let mut patch = Patch::gather(body, |i, row| {
            let p = bound(i);
            if body.basis.regions[i] != Region::Arm
                || body.basis.points[i][0] * side.sign() <= 0.
                || length(p) >= REACH * size
            {
                return None;
            }
            let low = Sample::part(row, joint + 2..joint + 24);
            // In front the change from upper arm to forearm takes less room than in the weights,
            // or skin beside the crease lags behind the radius.
            let along = dot(p, up) / size;
            let ahead = smooth(dot(p, front) / size, -0.005, 0.02);
            let share = low + (smooth(along, 0.035, -0.035) - low) * ahead;
            Some(Sample::between(
                i,
                p,
                (turn, low),
                rot(axis(spin, share * angle), p),
            ))
        });
        // The plane through the hinge that halves the bend.
        let straight = fore;
        let fore = rot(turn, fore);
        let (across, inward) = (unit(sub(up, fore)), unit(add(up, fore)));
        let along: Vec<_> = (patch.samples.iter())
            .map(|s| dot(bound(s.index), up) / size)
            .collect();
        let bend = smooth(BEND[key], 90., 145.);
        let part = |i: usize, p: Point, first: bool| -> Point {
            let way = along[i].signum();
            let distance = along[i].abs();
            let contact = bend * smooth(distance, 0.225, contact::FULL_CONTACT);
            let gap = (0.002 + 0.0003 * contact) * size * (distance / 0.04).tanh();
            let room = way * dot(p, across) - gap;
            // Round the incoming skin once. During relaxation enforce
            // the bound only where violated. Repeating the soft corner
            // also displaces skin already on its own side of the fold.
            let least = if first {
                0.5 * (room + room.hypot(0.0015 * size))
            } else {
                room.max(0.)
            };
            let inside = smooth(dot(p, inward) / size, -0.005, 0.015);
            add(p, mul(across, way * inside * (least - room)))
        };
        let (rings, faces) = patch.links(body, |_| true);
        for (i, s) in patch.samples.iter_mut().enumerate() {
            s.point = part(i, s.point, true);
        }
        let (mut rate, mut out) = (Vec::new(), Vec::new());
        for pass in 0..60 {
            if pass % 20 == 0 {
                rate = patch.squeezed(&rings, 1., 0.65);
            }
            if pass % 5 == 0 {
                out = outward(&faces, patch.samples.len(), |i| patch.samples[i].point);
            }
            for (i, ring) in rings.iter().enumerate().filter(|(i, _)| rate[*i] > 0.) {
                let middle = (ring.iter()).fold([0.; 3], |sum, &(j, part, _)| {
                    add(sum, mul(patch.samples[j].point, part))
                });
                let p = patch.samples[i].point;
                let ease = 0.7 * rate[i] * smooth(along[i].abs(), 0.23, 0.15);
                let step = sub(middle, p);
                let sink = (1. - INWARD) * dot(step, out[i]).min(0.);
                let step = sub(step, mul(out[i], sink));
                patch.samples[i].point = part(i, add(p, mul(step, ease)), false);
            }
        }
        // At the last part of the bend the point of the ulna
        // reaches the crease. Carry both banks away from it together.
        let fold = 0.018 * size * smooth(angle, 90., 145.);
        for (s, &along) in patch.samples.iter_mut().zip(&along) {
            let bearing = dot(s.point, inward) / size;
            let cover = smooth(bearing, -0.012, 0.02) * smooth(along.abs(), 0.085, 0.009);
            s.point = add(s.point, mul(inward, fold * cover));
        }
        // Each half of the arm with a little of the other, and its bone when straight and bent.
        let halves = [-1., 1.].map(|half| {
            let own = |f: &&[usize; 3]| f.iter().all(|&i| half * along[i] > -0.025);
            faces.iter().filter(own).copied().collect::<Vec<_>>()
        });
        let areas = |bent: bool, points: &[Point]| -> [f64; SECTIONS] {
            std::array::from_fn(|k| {
                let arm = usize::from(k > MIDDLE);
                let own = &halves[arm];
                let way = if bent {
                    [fore, up][arm]
                } else {
                    [straight, up][arm]
                };
                let at = mul(way, STEP * k.abs_diff(MIDDLE) as f64 * size);
                section(own.iter().map(|f| f.map(|i| sub(points[i], at))), way)
            })
        };
        let rest: Vec<_> = patch.samples.iter().map(|s| bound(s.index)).collect();
        let full = areas(false, &rest);
        let bulk = |points: &[Point]| -> f64 {
            (faces.iter().map(|f| f.map(|i| points[i])))
                .map(|[a, b, c]| dot(a, cross(b, c)) / 6.)
                .sum()
        };
        let mut slim: Vec<_> = patch.samples.iter().map(|s| s.point).collect();
        for _ in 0..2 {
            let now: Vec<_> = patch.samples.iter().map(|s| s.point).collect();
            let now = areas(true, &now);
            let mut wide: [f64; SECTIONS] =
                std::array::from_fn(|k| (full[k] / now[k].max(1e-9)).clamp(1., WIDEST));
            // Sections close to the hinge cut both halves. Go straight across.
            let sides = [wide[MIDDLE - 2], wide[MIDDLE + 2]];
            for (k, t) in [(MIDDLE - 1, 0.25), (MIDDLE, 0.5), (MIDDLE + 1, 0.75)] {
                wide[k] = (1. - t) * sides[0] + t * sides[1];
            }
            for _ in 0..6 {
                let last = wide;
                for k in 1..SECTIONS - 1 {
                    wide[k] = 0.25 * last[k - 1] + 0.5 * last[k] + 0.25 * last[k + 1];
                }
            }
            // The elbow itself is bone.
            for (k, wide) in wide.iter_mut().enumerate() {
                let far = STEP * k.abs_diff(MIDDLE) as f64;
                *wide = 1. + (*wide - 1.) * smooth(far, -0.03, 0.06);
            }
            for (s, &along) in patch.samples.iter_mut().zip(&along) {
                let place = (along / STEP + MIDDLE as f64).clamp(0., SECTIONS as f64 - 1.001);
                let (k, t) = (place as usize, place.fract());
                let more = (1. - t) * wide[k] + t * wide[k + 1] - 1.;
                let bone = mul(if along > 0. { up } else { fore }, along.abs() * size);
                let aside = dot(sub(s.point, bone), spin);
                let ease = more * smooth(along.abs(), 0.23, 0.15);
                s.point = add(s.point, mul(spin, ease * aside));
            }
        }
        // An oblique slice through the bind pose is not a section
        // through a straight arm. Set both candidate profiles against
        // the latter before deciding how much of the bulk to restore.
        let zero = hinge(body, side, 0.);
        let line: Vec<_> = patch
            .samples
            .iter()
            .zip(&rest)
            .map(|(s, &p)| mix(p, rot(zero, p), s.held))
            .collect();
        let mut broad: Vec<_> = patch.samples.iter().map(|s| s.point).collect();
        for profile in [&mut slim, &mut broad] {
            match_sections(
                profile,
                &along,
                &faces,
                &line,
                [rot(zero, straight), up],
                [fore, up],
                size,
            );
        }
        let [least, most] = [&slim, &broad].map(|p| bulk(p));
        // At full bend a little of the volume is lost again between
        // reference turns and in the taper back to the unmodified arm.
        let aim = bulk(&rest) * (1. + 0.008 * smooth(angle, 105., 138.));
        let share = ((aim - least) / (most - least).max(1e-9)).clamp(0., 1.);
        for ((s, a), b) in patch.samples.iter_mut().zip(slim).zip(broad) {
            s.point = mix(a, b, share);
        }
        for (s, along) in patch.samples.iter_mut().zip(along) {
            let shift = mul(sub(s.point, s.blended), smooth(along.abs(), 0.25, 0.19));
            s.point = add(s.blended, shift);
        }
        patch.finish(rows);
    }
    pair
}

/// Fit against a straight arm. A plane 60 mm from the hinge cuts
/// different parts of an adult and a child. Measure both that plane
/// and the corresponding plane on a person of 1.8 m. Keep the crease
/// still and return flesh to the back and sides, with a smooth transition
/// between the two measurements when their planes are close together.
fn match_sections(
    points: &mut [Point],
    along: &[f64],
    faces: &[[usize; 3]],
    straight: &[Point],
    before: [Point; 2],
    after: [Point; 2],
    size: f64,
) {
    let stations = [0.06 * size, 0.06];
    let areas = |points: &[Point], axes: [Point; 2]| {
        [0, 1].map(|arm| {
            let axis = axes[arm];
            stations.map(|d| {
                let at = mul(axis, d);
                area(
                    faces.iter().map(|f| f.map(|i| sub(points[i], at))),
                    axis,
                    partition(axis, axes[1 - arm], d),
                )
            })
        })
    };
    let full = areas(straight, before);
    let [fore, up] = after;
    let across = unit(cross(up, fore));
    let inward = unit(add(up, fore));
    let towards = after.map(|axis| unit(sub(inward, mul(axis, dot(inward, axis)))));
    let centre = 0.5 * (stations[0] + stations[1]);
    let extent = (stations[1] - stations[0]).abs().max(0.014 * size);
    let slope = if size == 1. {
        0.
    } else {
        (1. - size).signum() / extent
    };
    // The two planes are farther apart on a short shaft. Their union
    // already spreads the return by that difference. Shorten both
    // ramps to avoid giving back the same volume twice.
    let extra = (0.06 / size - 0.06).max(0.);
    let away = (0.07 - 0.8 * extra).max(0.035);
    let toward = (0.05 - 0.6 * extra).max(0.025);
    // Leave a little room for the arm turning between stations.
    for _ in 0..6 {
        let now = areas(points, after);
        let short = [0, 1].map(|arm| {
            [0, 1].map(|i| (0.99 * full[arm][i] / now[arm][i].max(1e-9) - 1.).clamp(-0.15, 0.34))
        });
        for (p, &along) in points.iter_mut().zip(along) {
            let arm = usize::from(along > 0.);
            let at = dot(*p, after[arm]);
            // Spread the return along the shaft. A short pad makes a second
            // elbow on the back of the arm, just beyond the section.
            let pad = stations.map(|x| {
                smooth(
                    (at - x).abs() / size,
                    if at >= x { away } else { toward },
                    0.005,
                )
            });
            let ease = pad[0].max(pad[1])
                * smooth(along.abs(), 0.004, 0.030)
                * smooth(along.abs(), 0.193, contact::FULL_SECTION);
            let t = (0.5 + (at - centre) * slope).clamp(0., 1.);
            let change = (1. - t) * short[arm][0] + t * short[arm][1];
            // Share 73% across the hinge. The rest moves only half
            // the circumference, the surface facing away from the fold.
            let side = dot(*p, across);
            let back = dot(*p, towards[arm]).min(0.);
            let correction = add(mul(across, 0.73 * side), mul(towards[arm], 0.54 * back));
            *p = add(*p, mul(correction, ease * change * 0.62));
        }
    }
}

/// The turn shared by the two forearm joints, in degrees. The first
/// joint also carries the bend, so read the second. Equivalent
/// quaternions q and -q give exactly the same signed turn.
fn roll(body: &Body, frame: &Frame, joint: usize) -> f64 {
    let q = frame.local[joint + 3];
    let along = dot(direction(body, joint + 2), [q.x, q.y, q.z]) * q.w.signum();
    2. * along.atan2(q.w.abs()).to_degrees()
}

/// The near-straight arm, then indices into BEND. The last two
/// stations let the point of the elbow stay put as the crease folds.
pub(super) const ROLL: [Option<usize>; 4] = [None, Some(1), Some(3), Some(4)];
const HALF: f64 = 40.;
pub(crate) const TURN: [f64; 2] = [-HALF, HALF];
pub(super) const TURNS: usize = 2 * ROLL.len();
pub(super) const CHANNELS: usize = 3 * ROLL.len();

fn roll_angle(station: usize) -> f64 {
    ROLL[station].map_or(0., |k| BEND[k])
}

/// The two end poses contain both swing (sin) and shortening (1 - cos).
/// Between them the swing grows faster. Apply the turn on its own side
/// and undo the excess shortening with a third channel, minus the mean
/// of the two end poses. The three coefficients stay in [0,1] even in
/// a viewer which cannot extrapolate beyond a morph target.
/// A small turn, up to that of the hanging arm, needs no correction.
pub(super) fn rolls(body: &Body, frame: &Frame, joint: usize) -> [f64; CHANNELS] {
    let mut weights = [0.; CHANNELS];
    let turn = roll(body, frame, joint);
    if turn.abs() <= 6. + 1e-9 {
        return weights;
    }
    let end = HALF.to_radians();
    let angle = turn.clamp(-HALF, HALF).to_radians();
    let scale = smooth(turn.abs(), 6., 14.);
    let even = (1. - angle.cos()) / (1. - end.cos()) * scale;
    let odd = angle.sin() / end.sin() * scale;
    let bend = bend(body, frame, joint);
    let mut prior = 0.;
    for station in 1..ROLL.len() {
        let next = roll_angle(station);
        if bend <= next + 1e-9 || station == ROLL.len() - 1 {
            let t = ((bend - prior) / (next - prior)).clamp(0., 1.);
            for (k, part) in [(station - 1, 1. - t), (station, t)] {
                for (i, arc) in [-odd, odd, odd.abs() - even].into_iter().enumerate() {
                    let w = arc * part;
                    if w > 1e-10 {
                        weights[3 * k + i] = w;
                    }
                }
            }
            break;
        }
        prior = next;
    }
    weights
}

/// A bend with a turn of the palm. These are the same two joint
/// rotations that the skin uses, in the bind frame of each arm.
pub(crate) fn rolled(body: &Body, side: Side, station: usize, turn: f64) -> [Q; 2] {
    let base = hinge(body, side, roll_angle(station));
    let half = axis(direction(body, side.arm() + 2), turn);
    [compose(base, half), half]
}

/// The skin over the elbow moves much less than the shaft. Work out
/// what displacement before skinning will let the skin follow the
/// bend at the hinge and take up the turn farther down the forearm.
/// Fit just the difference from the same bend without the turn.
pub(super) fn unroll(body: &Body, key: usize, neutral: Option<&Pair>) -> Pair {
    // Through a full bend the banks can meet more than 120 mm from
    // the hinge. Ease into the shaft's full turn beyond that contact.
    let length_m = 0.224;
    let station = key / 2;
    let twist = TURN[key % 2];
    let mut result = Pair::default();
    for (which, side) in [Side::Left, Side::Right].into_iter().enumerate() {
        let j = side.arm();
        let elbow = body.joints[j + 2].head_m;
        let size = dist(body.joints[j].head_m, elbow) / LENGTH;
        let up = mul(direction(body, j), -1.);
        let way = direction(body, j + 2);
        let base = hinge(body, side, roll_angle(station));
        let [full, half] = rolled(body, side, station, twist);
        let mut rest = body.vertices.to_vec();
        if let Some(pair) = neutral {
            pair.apply(&mut rest, which, 1.);
        }
        let patch = Patch::gather(body, |i, row| {
            if body.basis.regions[i] != Region::Arm || body.basis.points[i][0] * side.sign() <= 0. {
                return None;
            }
            let r = sub(body.vertices[i], elbow);
            let distance = dot(r, up).abs() / size;
            if length(r) > 0.24 * size || distance >= length_m {
                return None;
            }
            let forearm = Sample::part(row, j + 2..j + 24);
            if forearm < 1e-6 {
                return None;
            }
            let distal = Sample::part(row, j + 3..j + 24) / forearm;
            let combine = |p: Point| mix(p, rot(full, mix(p, rot(half, p), distal)), forearm);
            let p = sub(rest[i], elbow);
            let fixed = 0.96 * smooth(distance, length_m, 0.4 * length_m);
            let bent = compose(base, axis(way, twist * (1. + distal) * (1. - fixed)));
            let fade = smooth(distance, length_m, 0.72 * length_m);
            let target = mix(combine(p), mix(p, rot(bent, p), forearm), fade);
            Some(Sample::blend(i, p, forearm, combine, target))
        });
        patch.finish(&mut result.0[which]);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Pose, math::normals, parse};

    #[test]
    fn a_section_closes_across_the_crease_even_when_the_cut_is_off_centre() {
        // Open tube with a 120 x 40 mm rectangular section. Only
        // part of it belongs to this side of the fold. The closing
        // segment on the crease must count towards its area.
        let rim = [[-0.03, -0.02], [0.09, -0.02], [0.09, 0.02], [-0.03, 0.02]];
        let mut faces = Vec::new();
        for i in 0..4 {
            let [x, y] = rim[i];
            let [u, v] = rim[(i + 1) % 4];
            let a = [x, y, -0.01];
            let b = [u, v, 0.01];
            faces.extend([[a, [u, v, -0.01], b], [a, b, [x, y, 0.01]]]);
        }
        let way = [0., 0., 1.];
        let cut = |other| area(faces.iter().copied(), way, partition(way, other, 0.06));
        assert!((cut([0., 0., -1.]) - 0.0048).abs() < 1e-12);
        // The two bisectors cut at x = 60 mm and 30 mm respectively.
        assert!((cut([1., 0., 0.]) - 0.0036).abs() < 1e-12);
        assert!((cut([0.8, 0., 0.6]) - 0.0024).abs() < 1e-12);
    }

    #[test]
    fn a_partial_roll_follows_the_arc_on_both_sides_of_every_knot() {
        let body = Body::fit(&parse("26y woman 165cm 60kg").unwrap()).unwrap();
        let joint = Side::Left.arm();
        let end = HALF.to_radians();
        for bend in [0., 35., 70., 98., 128., 136., 145.] {
            for turn in [-75_f64, -40., -12., 0., 40., 80.] {
                let mut p = Pose::preset("stand").unwrap();
                p.edit(&format!("left.elbow={bend}")).unwrap();
                p.edit(&format!("left.pronate={turn}")).unwrap();
                let mut frame = body.probe_bend(&p).unwrap();
                let w = rolls(&body, &frame, joint);
                assert!(w.iter().all(|x| (0.0..=1.).contains(x)));
                assert_eq!(rolls(&body, &frame, Side::Right.arm()), [0.; CHANNELS]);
                if turn.abs() <= 12. {
                    assert_eq!(w, [0.; CHANNELS]);
                } else {
                    let angle = (0.5 * turn).to_radians();
                    let mut swing = 0.;
                    let mut loss = 0.;
                    let mut moment = 0.;
                    let (stations, rest) = w.as_chunks::<3>();
                    assert!(rest.is_empty());
                    for (k, &[negative, positive, arc]) in stations.iter().enumerate() {
                        assert_eq!(negative * positive, 0.);
                        let step = (positive - negative) * end.sin();
                        swing += step;
                        loss += (positive + negative - arc) * (1. - end.cos());
                        moment += roll_angle(k) * step;
                    }
                    assert!((swing - angle.sin()).abs() < 1e-9);
                    assert!((loss - (1. - angle.cos())).abs() < 1e-9);
                    assert!((moment - bend * swing).abs() < 1e-8);
                }
                for k in [joint + 2, joint + 3] {
                    let q = frame.local[k];
                    frame.local[k] = Q::new(-q.x, -q.y, -q.z, -q.w);
                    assert_eq!(rolls(&body, &frame, joint), w);
                }
            }
        }
    }

    #[test]
    fn only_the_bend_drives_the_fields() {
        let b = Body::fit(&parse("28y man 180cm 78kg").unwrap()).unwrap();
        let at = |edits: &[&str]| {
            let mut p = Pose::preset("stand").unwrap();
            for edit in edits {
                p.edit(edit).unwrap();
            }
            weights(&b, &b.probe_bend(&p).unwrap(), Side::Left.arm())
        };
        assert_eq!(weights(&b, &b.bind_frame(), 50), [0.; BEND.len()]);
        assert_eq!(at(&["left.elbow=8"]), [0.; BEND.len()]);
        assert!(at(&[])[0] > 0.);
        for (key, angle) in BEND.into_iter().enumerate() {
            let w = at(&[&format!("left.elbow={angle}")]);
            let turned = at(&[
                &format!("left.elbow={angle}"),
                "left.pronate=70",
                "left.shoulder=60",
                "left.arm_twist=30",
            ]);
            for k in 0..BEND.len() {
                assert!(
                    (w[k] - f64::from(k == key)).abs() < 1e-6,
                    "{angle} {k} {w:?}"
                );
                assert!((w[k] - turned[k]).abs() < 1e-6, "{angle} {k} {turned:?}");
            }
        }
    }

    /// Against an arm that hangs almost straight, the volume stays within 4 percent at every bend
    /// and the area 60 mm from the elbow within 8 percent up to a right angle. Holding the area as well would inflate the arm,
    /// because skin also comes out behind the hinge. Beyond a right angle the halves press on
    /// each other there and flesh has to give way. Without the fields a very heavy arm lost a
    /// quarter of that area at a right angle.
    #[test]
    fn a_bent_arm_keeps_its_thickness() {
        std::thread::scope(|s| {
            for desc in [
                "28y man 180cm 78kg",
                "28y man 178cm 130kg",
                "8y boy 128cm 26kg",
                "28y woman 188cm 55kg 18% body fat",
            ] {
                s.spawn(move || {
                    let b = Body::fit(&parse(desc).unwrap()).unwrap();
                    let joint = Side::Left.arm();
                    let size = dist(b.joints[joint].head_m, b.joints[joint + 2].head_m) / LENGTH;
                    let up = mul(direction(&b, joint), -1.);
                    let along: Vec<_> = (0..b.vertices.len())
                        .map(|i| {
                            let p = sub(b.vertices[i], b.joints[joint + 2].head_m);
                            let ours = b.basis.regions[i] == Region::Arm
                                && b.basis.points[i][0] > 0.
                                && length(p) < 0.24 * size;
                            if ours { dot(p, up) / size } else { f64::NAN }
                        })
                        .collect();
                    let areas = |points: &[Point], heads: &[Point]| {
                        [(1., joint), (-1., joint + 4)].map(|(half, to)| {
                            let elbow = heads[joint + 2];
                            let way = unit(sub(heads[to], elbow));
                            let at = add(elbow, mul(way, 0.06 * size));
                            let own = |f: &[usize; 3]| f.iter().all(|&i| half * along[i] > -0.025);
                            section(
                                (b.triangles().iter().map(|f| f.map(|i| i as usize)))
                                    .filter(own)
                                    .map(|f| f.map(|i| sub(points[i], at))),
                                way,
                            )
                        })
                    };
                    // Compare within one posture. The drawn pose holds the shoulder differently.
                    let bent = |angle: i32| {
                        let mut pose = Pose::preset("stand").unwrap();
                        pose.edit(&format!("left.elbow={angle}")).unwrap();
                        // Keep exercising the entire correction field, including
                        // samples beyond this person's authoring limit.
                        b.probe_bend(&pose).unwrap()
                    };
                    let straight = bent(15);
                    let rest = b.skin_frame(&straight).unwrap();
                    let full = areas(&rest, straight.heads());
                    // The skin of the arm around the elbow, as a cone with its tip in the hinge.
                    let bulk = |points: &[Point], heads: &[Point]| -> f64 {
                        (b.triangles().iter().map(|f| f.map(|i| i as usize)))
                            .filter(|f| f.iter().all(|&i| along[i].is_finite()))
                            .map(|f| f.map(|i| sub(points[i], heads[joint + 2])))
                            .map(|[p, q, r]| dot(p, cross(q, r)) / 6.)
                            .sum()
                    };
                    let whole = bulk(&rest, straight.heads());
                    for angle in [45, 70, 90, 110, 128, 130, 145] {
                        let frame = bent(angle);
                        // The fields follow the local turns. The skin follows the world ones.
                        let mut plain = frame.clone();
                        plain.local.fill(Q::identity());
                        let skins = [&frame, &plain].map(|f| b.skin_frame(f).unwrap());
                        let [held, lost] =
                            [&skins[0], &skins[1]].map(|p| bulk(p, frame.heads()) / whole);
                        println!("{desc} {angle} volume {held} {lost}");
                        assert!((held - 1.).abs() < 0.04, "{desc} {angle} {held}");
                        assert!(angle < 90 || lost < 0.93, "{desc} {angle} {lost}");
                        if angle > 90 {
                            continue;
                        }
                        let [now, thin] = [&skins[0], &skins[1]].map(|p| areas(p, frame.heads()));
                        for k in 0..2 {
                            let [now, thin] = [now, thin].map(|a| a[k] / full[k]);
                            println!("{desc} {angle} {now} {thin}");
                            assert!((now - 1.).abs() < 0.08, "{desc} {angle} {now}");
                            assert!(angle < 90 || thin < 0.85, "{desc} {angle} {thin}");
                        }
                    }
                });
            }
        });
    }

    /// Points of the arm that lie more than half a millimetre inside other skin. Without the field
    /// 30 to 320 pairs of triangles crossed at the full bend.
    #[test]
    fn a_bent_arm_does_not_cut_through_itself() {
        std::thread::scope(|s| {
            for desc in [
                "28y man 180cm 78kg",
                "28y woman 188cm 55kg 18% body fat",
                "8y boy 128cm 20kg",
                "28y man 178cm 100kg 10% body fat",
            ] {
                s.spawn(move || {
                    let b = Body::fit(&parse(desc).unwrap()).unwrap();
                    let size = b.person.height_m / 1.8;
                    for angle in [60, 100, 130, 145] {
                        let mut pose = Pose::preset("stand").unwrap();
                        pose.edit(&format!("left.elbow={angle}")).unwrap();
                        pose.edit("left.abduct=25").unwrap();
                        let frame = b.probe_bend(&pose).unwrap();
                        let skin = b.collider(&frame).unwrap();
                        let points = skin.vertices();
                        let out = normals(points, b.triangles());
                        let elbow = frame.heads()[Side::Left.arm() + 2];
                        let sunk = (0..points.len())
                            .filter(|&i| dist(points[i], elbow) < 0.16 * size)
                            .filter(|&i| {
                                let probe = add(points[i], mul(out[i], 3e-4));
                                skin.query(probe).unwrap().signed_distance_m < -5e-4
                            })
                            .count();
                        assert_eq!(sunk, 0, "{desc} {angle}");
                    }
                });
            }
        });
    }
}
