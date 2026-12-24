//! Bending the elbow. Blending two positions of the skin draws the joint in, so that the head of
//! the radius comes out in the crease, and at a full bend forearm and upper arm cut through each
//! other. At three angles let the skin turn about the hinge instead, keep each half of the arm on
//! its side of the plane that halves the bend, and let squeezed skin spread along the arm. Then
//! the arm widens where the bend presses flesh out of it, until it has its volume back.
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
pub(super) const BEND: [f64; 3] = [70., 110., 145.];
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
    let mut twice = 0.;
    for p in faces {
        let d = p.map(|v| dot(v, way));
        let mut ends = [None; 2];
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            if (d[i] > 0.) != (d[j] > 0.) {
                ends[usize::from(d[i] > 0.)] = Some(mix(p[i], p[j], d[i] / (d[i] - d[j])));
            }
        }
        if let [Some(a), Some(b)] = ends {
            twice += dot(cross(a, b), way);
        }
    }
    0.5 * twice.abs()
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
        // What blending cuts off grows faster than the angle.
        if angle == BEND[0] { t.powf(1.3) } else { t }
    });
    std::array::from_fn(|k| knots[k] - knots.get(k + 1).unwrap_or(&0.))
}

/// The turn of the elbow joint for one of the fitted bends, with the palm facing the thigh.
pub(crate) fn reference(body: &Body, side: Side, key: usize) -> Q {
    let joint = side.arm();
    let lower = arc(direction(body, joint), DOWN);
    let fore = rot(lower, direction(body, joint + 2));
    let straight = compose(arc(fore, DOWN), lower);
    compose(
        inverse(lower),
        compose(axis([1., 0., 0.], -BEND[key]), straight),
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
        let part = |i: usize, p: Point| -> Point {
            let way = along[i].signum();
            let gap = 0.002 * size * (along[i].abs() / 0.04).tanh();
            let room = way * dot(p, across) - gap;
            // A soft corner, so that the crease has no edge.
            let least = 0.5 * (room + room.hypot(0.0015 * size));
            let inside = smooth(dot(p, inward) / size, -0.005, 0.015);
            add(p, mul(across, way * inside * (least - room)))
        };
        let (rings, faces) = patch.links(body, |_| true);
        for (i, s) in patch.samples.iter_mut().enumerate() {
            s.point = part(i, s.point);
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
                patch.samples[i].point = part(i, add(p, mul(step, ease)));
            }
        }
        // Each half of the arm with a little of the other, and its bone when straight and bent.
        let halves = [(-1., straight, fore), (1., up, up)].map(|(half, rest, bent)| {
            let own = |f: &&[usize; 3]| f.iter().all(|&i| half * along[i] > -0.025);
            let own: Vec<_> = faces.iter().filter(own).copied().collect();
            (own, rest, bent)
        });
        let areas = |bent: bool, points: &[Point]| -> [f64; SECTIONS] {
            std::array::from_fn(|k| {
                let (own, rest, now) = &halves[usize::from(k > MIDDLE)];
                let way = if bent { *now } else { *rest };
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
        let slim: Vec<_> = patch.samples.iter().map(|s| s.point).collect();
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
        // All of this went along the hinge, so the volume grows in step with the share taken.
        let broad: Vec<_> = patch.samples.iter().map(|s| s.point).collect();
        let [least, most] = [&slim, &broad].map(|p| bulk(p));
        let share = ((bulk(&rest) - least) / (most - least).max(1e-9)).clamp(0., 1.);
        for (s, slim) in patch.samples.iter_mut().zip(slim) {
            s.point = add(slim, mul(sub(s.point, slim), share));
        }
        for (s, along) in patch.samples.iter_mut().zip(along) {
            let shift = mul(sub(s.point, s.blended), smooth(along.abs(), 0.25, 0.19));
            s.point = add(s.blended, shift);
        }
        patch.finish(rows);
    }
    pair
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Pose, math::normals, parse};

    #[test]
    fn only_the_bend_drives_the_fields() {
        let b = Body::fit(&parse("28y man 180cm 78kg").unwrap()).unwrap();
        let at = |edits: &[&str]| {
            let mut p = Pose::preset("stand").unwrap();
            for edit in edits {
                p.edit(edit).unwrap();
            }
            weights(&b, &b.pose(&p).unwrap(), Side::Left.arm())
        };
        assert_eq!(weights(&b, &b.bind_frame(), 50), [0.; 3]);
        assert_eq!(at(&["left.elbow=8"]), [0.; 3]);
        assert!(at(&[])[0] > 0.);
        for (key, angle) in BEND.into_iter().enumerate() {
            let w = at(&[&format!("left.elbow={angle}")]);
            let turned = at(&[
                &format!("left.elbow={angle}"),
                "left.pronate=70",
                "left.shoulder=60",
                "left.arm_twist=30",
            ]);
            for k in 0..3 {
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
                        b.pose(&pose).unwrap()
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
                    for angle in [45, 70, 90, 110, 130, 145] {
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
                        let frame = b.pose(&pose).unwrap();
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
