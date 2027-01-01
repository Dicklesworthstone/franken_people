use super::*;
use crate::{EXAMPLE_CHILD, Goal, Site, parse};

/// Hands of three sizes.
const PEOPLE: [&str; 3] = ["28y man 178cm 78kg", "26y woman 165cm 60kg", EXAMPLE_CHILD];

fn fit(desc: &str) -> Body {
    Body::fit(&parse(desc).unwrap()).unwrap()
}

/// The joint that holds most of a point.
fn holder(b: &Body, i: usize) -> usize {
    usize::from(b.skin()[i].joints[0])
}

/// Smallest distance between the skin of the thumb and of a finger, and the deepest that the
/// finger lies inside the thumb, in millimetres on the posed mesh.
fn skins(b: &Body, frame: &Frame, side: Side, finger: usize) -> (f64, f64) {
    let v = b.skin_frame(frame).unwrap();
    let n = normals(&v, b.triangles());
    let ends = |k: usize| -> Vec<usize> {
        let first = side.arm() + ROOTS[k] + 1;
        (0..v.len())
            .filter(|&i| (first..first + 2).contains(&holder(b, i)))
            .collect()
    };
    let (thumb, other) = (ends(0), ends(finger + 1));
    let (mut near, mut deep) = (f64::INFINITY, 0_f64);
    for &i in &other {
        let (d, k) = thumb
            .iter()
            .map(|&k| (dist(v[i], v[k]), k))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap();
        near = near.min(d);
        let inside = -dot(sub(v[i], v[k]), n[k]);
        if d < 0.012 {
            deep = deep.max(inside);
        }
    }
    (near * 1000., deep * 1000.)
}

#[test]
fn the_thumb_meets_every_finger_on_hands_of_three_sizes() {
    // A hand that starts closed around a wheel has to manage too.
    let closed = [(PEOPLE[1], "drive")];
    for (desc, start) in PEOPLE.map(|p| (p, "stand")).into_iter().chain(closed) {
        let base = Pose::preset(start).unwrap();
        let b = fit(desc);
        for pinch in Pinch::ALL {
            let [left, right] = [Side::Left, Side::Right].map(|side| {
                let pose = b.pinch(&base, side, pinch).unwrap();
                pose.validate().unwrap();
                // Only the thumb and that finger move.
                let (was, now) = (Digits::of(&base, side), Digits::of(&pose, side));
                for k in 0..4 {
                    assert_eq!(was.fingers[k] == now.fingers[k], k != pinch.finger());
                }
                let frame = b.pose(&pose).unwrap();
                (now, b.touch(&frame, side, pinch).unwrap(), frame)
            });
            let (_, t, frame) = &left;
            let label = format!("{desc} {start} {t:?}");
            assert!(t.gap_mm > 0. && t.gap_mm < 2. * TOUCH_MM, "{label}");
            // From an open hand the pads meet. Curled neighbours keep a finger from turning
            // toward the thumb, and it then touches with its side or its tip.
            if start == "stand" {
                assert!(t.thumb_off_centre_deg < 60., "{label}");
                assert!(t.finger_off_centre_deg < 70., "{label}");
            }
            // The posed skin agrees: it touches, and neither digit crosses the other.
            let (near, deep) = skins(&b, frame, Side::Left, pinch.finger());
            assert!(near < 0.5 && deep == 0., "{label} {near} {deep}");
            // The other hand does the same.
            for (l, r) in left.0.thumb.iter().zip(&right.0.thumb) {
                assert!((l - r).abs() < 0.5, "{label} {:?}", right.0);
            }
        }
    }
}

/// Triangles between the wrist, the palm and the thumb that face the wrong way, once their
/// resting direction has turned with the skin.
fn turned_over(b: &Body, frame: &Frame, side: Side) -> usize {
    let base = side.arm();
    let rest = b.vertices();
    let v = b.skin_frame(frame).unwrap();
    let area = |v: &[Point], [a, b, c]: [usize; 3]| cross(sub(v[b], v[a]), sub(v[c], v[a]));
    b.triangles()
        .iter()
        .map(|t| t.map(|i| i as usize))
        .filter(|t| {
            t.iter()
                .all(|&i| (base + 4..base + 8).contains(&holder(b, i)))
        })
        .filter(|&t| {
            let before = area(rest, t);
            let expected = t.iter().fold([0.; 3], |sum, &i| {
                let row = &b.skin()[i];
                row.joints
                    .iter()
                    .zip(&row.weights)
                    .fold(sum, |s, (&j, &w)| {
                        add(s, mul(rot(frame.world[usize::from(j)], before), w))
                    })
            });
            dot(area(&v, t), expected) < 0.
        })
        .count()
}

#[test]
fn a_fist_brings_the_thumb_close_without_burying_the_index() {
    for desc in [
        "28y man 180cm 78kg",
        "26y woman 165cm 60kg",
        "28y woman 175cm 50kg",
        "28y man 178cm 130kg",
        "8y boy 128cm 26kg",
    ] {
        let b = fit(desc);
        let mut pose = Pose::preset("stand").unwrap();
        pose.edit("right.pronate=40").unwrap();
        pose.edit("abduct=15").unwrap();
        pose.edit("thumb=40").unwrap();
        for name in ["index", "middle", "ring", "little"] {
            pose.edit(&format!("{name}=90")).unwrap();
        }
        let frame = b.pose(&pose).unwrap();
        for side in [Side::Left, Side::Right] {
            let (gap, depth) = skins(&b, &frame, side, 0);
            // Nearest vertices in mm, not a promise of fingertip
            // contact. A raised thumb could pass the depth test alone.
            let span_mm = 1000. * b.palm_length(side);
            assert!(
                gap < 0.03 * span_mm && depth == 0.,
                "{desc} {side:?} gap {gap} depth {depth}"
            );
            assert_eq!(turned_over(&b, &frame, side), 0, "{desc} {side:?}");
        }
    }
}

#[test]
fn the_web_of_the_thumb_does_not_turn_over() {
    for desc in PEOPLE {
        let b = fit(desc);
        let base = Pose::preset("stand").unwrap();
        for (side, hand) in [(Side::Left, "left"), (Side::Right, "right")] {
            for pinch in Pinch::ALL {
                let frame = b.pose(&b.pinch(&base, side, pinch).unwrap()).unwrap();
                assert_eq!(turned_over(&b, &frame, side), 0, "{desc} {hand} {pinch:?}");
            }
            // Sweep, lift and curl include a flat curl against the palm.
            // The first web used to fold inside out in that last pose.
            for [across, lift, curl] in [
                [0., 0., 0.],
                [22., 26., 32.],
                [-17., 0., 0.],
                [-17., 0., 80.],
                [-17., 38., 0.],
                [-17., 38., 80.],
                [0., 0., 80.],
                [36., 0., 0.],
                [36., 38., 0.],
                [36., 38., 80.],
                [36., 0., 80.],
                [-17., -4., 80.],
                [0., -4., 80.],
                [36., -4., 80.],
            ] {
                let mut p = base.clone();
                for (key, angle) in [
                    ("thumb_across", across),
                    ("thumb_lift", lift),
                    ("thumb", curl),
                ] {
                    p.set(&format!("{hand}.{key}"), angle).unwrap();
                }
                let n = turned_over(&b, &b.pose(&p).unwrap(), side);
                assert_eq!(n, 0, "{desc} {hand} {across} {lift} {curl}");
            }
            // The count notices a thumb that goes twice as far as its joint allows.
            let mut far = base.clone();
            far.angles_deg.insert(format!("{hand}.thumb_across"), 80.);
            assert!(turned_over(&b, &b.articulate(&far).unwrap(), side) > 0);
        }
    }
}

#[test]
fn a_pinched_object_goes_where_it_is_asked() {
    let b = fit(PEOPLE[1]);
    let side = Side::Right;
    let held = b
        .pinch(&Pose::preset("stand").unwrap(), side, Pinch::Middle)
        .unwrap();
    let goal = Goal {
        site: Site::Pinch,
        ..Goal::new(side, [-0.12, -0.42, 1.15])
    };
    let (pose, _) = b
        .reach_exact(&held, std::slice::from_ref(&goal), true)
        .unwrap();
    let frame = b.pose(&pose).unwrap();
    let touch = b.touch(&frame, side, Pinch::Middle).unwrap();
    assert!(dist(touch.contact_m, goal.target_m) < 1e-3, "{touch:?}");
    assert!(touch.gap_mm < 0.2);
    assert!(dist(b.hand_m(&frame, side, Site::Pinch).unwrap(), goal.target_m) < 1e-3);
}
