use super::*;
use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, Key, Pose, Support, parse};

fn fit(text: &str) -> Body {
    Body::fit(&parse(text).unwrap()).unwrap()
}

fn between(a: Pose, b: Pose, seconds: f64) -> Clip {
    Clip {
        keys: vec![
            Key {
                time_s: 0.,
                pose: a,
            },
            Key {
                time_s: seconds,
                pose: b,
            },
        ],
        ..Clip::default()
    }
}

fn load(b: &Body, c: &Clip, carried: &[Carry]) -> LoadReport {
    b.loads(c, 30, carried, || Ok(())).unwrap()
}

fn joint<'a>(r: &'a LoadReport, name: &str) -> &'a JointLoad {
    r.joints.iter().find(|j| j.joint == name).unwrap()
}

#[test]
fn a_still_body_needs_its_weight_under_its_centre() {
    for text in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
        let b = fit(text);
        let pose = Pose::preset("stand").unwrap();
        let r = load(&b, &between(pose.clone(), pose.clone(), 1.), &[]);
        let weight = b.person().request.mass_kg * GRAVITY_M_S2;
        for s in &r.history {
            assert!((s.force_n[2] / weight - 1.).abs() < 1e-9);
            assert!(s.force_n[0].hypot(s.force_n[1]) < 1e-6 * weight);
            let p = s.center_of_pressure_m.unwrap();
            assert!((p[0] - s.com_m[0]).hypot(p[1] - s.com_m[1]) < 1e-9);
            assert!((s.left_share.unwrap() - 0.5).abs() < 0.01);
            assert!(s.margin_m.unwrap() > 0.02);
        }
        assert_eq!(r.unsupported_samples, 0);
        assert!(r.required_friction < 1e-9);
        // A hanging arm matches the sum of weight times lever, worked out separately.
        let t = Pose::preset("t-pose").unwrap();
        let r = load(&b, &between(t.clone(), t.clone(), 1.), &[]);
        let (f, m) = (b.pose(&t).unwrap(), b.mass_model().unwrap());
        let shoulder = f.heads()[50];
        let want: f64 = m.segments[3..6]
            .iter()
            .map(|s| {
                let c = s.centre(&b, &f);
                s.mass_kg * GRAVITY_M_S2 * (c[0] - shoulder[0]).hypot(c[1] - shoulder[1])
            })
            .sum();
        let got = joint(&r, "left.shoulder").peak_moment_nm;
        assert!((got / want - 1.).abs() < 0.002, "{got} {want}");
    }
}

#[test]
fn a_known_vertical_acceleration_appears_in_the_force() {
    let b = fit(EXAMPLE_ADULT);
    let low = Pose {
        support: Support::Free,
        ..Pose::preset("stand").unwrap()
    };
    let mut high = low.clone();
    high.translation_m = [0.1, 0., 0.2];
    let seconds = 1.2;
    let r = load(&b, &between(low, high, seconds), &[]);
    // The easing polynomial peaks at 10/√3 of the distance over time squared.
    let peak = 10. / 3_f64.sqrt() * 0.2 / (seconds * seconds);
    let (up, down) = (
        r.peak_vertical_body_weights - 1.,
        1. - r.least_vertical_body_weights,
    );
    assert!((up - peak / GRAVITY_M_S2).abs() < 0.003, "{up}");
    assert!((down - peak / GRAVITY_M_S2).abs() < 0.003, "{down}");
    // The body lifts off, so nothing under it can supply that force.
    assert!(r.unsupported_samples > 0);
}

#[test]
fn total_moment_equals_the_rate_of_angular_momentum() {
    // Rebuild the whole-body balance from momentum alone with a different time step.
    let b = fit("26y woman 165cm 60kg");
    let clip = Clip::preset("prep", 2.).unwrap();
    let r = b.loads(&clip, 20, &[], || Ok(())).unwrap();
    let model = b.mass_model().unwrap();
    let momentum = |t: f64| {
        let h = 0.0005;
        let at = |t: f64| b.pose(&clip.resolve(&b, t).unwrap()).unwrap();
        let (a, m, c) = (at(t - h), at(t), at(t + h));
        model.segments.iter().fold([0.; 3], |sum, s| {
            let v = mul(sub(s.centre(&b, &c), s.centre(&b, &a)), 0.5 / h);
            let w = mul(turn(a.world[s.carrier], c.world[s.carrier]), 0.5 / h);
            let orbit = cross(s.centre(&b, &m), mul(v, s.mass_kg));
            add(sum, add(orbit, spin(s, m.world[s.carrier], w)))
        })
    };
    let mut largest = 0_f64;
    for s in &r.history[4..36] {
        let h = 0.001;
        let rate = mul(sub(momentum(s.time_s + h), momentum(s.time_s - h)), 0.5 / h);
        let weight = cross(s.com_m, mul(UP, model.mass_kg * GRAVITY_M_S2));
        let want = add(rate, weight);
        let p = s.center_of_pressure_m.unwrap();
        // About a horizontal axis the ground force at its centre supplies everything.
        let got = cross([p[0], p[1], 0.], s.force_n);
        assert!((got[0] - want[0]).abs() < 0.15 && (got[1] - want[1]).abs() < 0.15);
        largest = largest.max(length(rate));
    }
    assert!(largest > 30., "the clip has to exercise the dynamic terms");
}

#[test]
fn faster_squats_need_more_force() {
    let b = fit(EXAMPLE_ADULT);
    let at = |seconds: f64| load(&b, &Clip::preset("squat", seconds).unwrap(), &[]);
    let (slow, medium, quick) = (at(6.), at(3.), at(1.2));
    // The same path in twice the time needs a quarter of the push beyond body weight.
    let beyond = |r: &LoadReport| r.peak_vertical_body_weights - 1.;
    let ratio = beyond(&medium) / beyond(&slow);
    assert!((ratio - 4.).abs() < 0.1, "{ratio}");
    assert!(quick.peak_vertical_body_weights > slow.peak_vertical_body_weights + 0.3);
    assert!(quick.least_vertical_body_weights < 0.75);
    let knee = |r: &LoadReport| joint(r, "left.knee").peak_moment_nm;
    assert!(knee(&quick) > knee(&slow));
    // A deep bodyweight squat loads each knee by roughly one newton metre per kilogram.
    let per_kg = joint(&slow, "left.knee").peak_per_kg;
    assert!((0.4..2.2).contains(&per_kg), "{per_kg}");
    let sides = joint(&slow, "right.knee").peak_moment_nm / knee(&slow);
    assert!((sides - 1.).abs() < 0.05);
}

#[test]
fn a_squat_keeps_its_pressure_on_the_feet() {
    // Interpolating the two authored poses alone left the adult example unsupported in 37 of
    // 61 samples, with the centre of pressure up to 25 cm behind the heels.
    for text in [
        EXAMPLE_ADULT,
        EXAMPLE_CHILD,
        "26y woman 165cm 60kg",
        "8y boy 128cm 26kg",
        "36y man 160cm 100kg",
        "78y woman 158cm 62kg",
    ] {
        let b = fit(text);
        let mut clip = Clip::preset("squat", 2.5).unwrap();
        let r = load(&b, &clip, &[]);
        let least = r.least_margin_m.unwrap();
        assert!(r.unsupported_samples == 0 && least > 0.01, "{text} {least}");
        assert!(r.sole_penetration_m < 0.002, "{text}");
        let (samples, report) = clip.sample(&b, 24).unwrap();
        assert!(report.peak_left_foot_drift_m < 1e-4 && report.peak_right_foot_drift_m < 1e-4);
        assert!(report.least_balance_margin_mm.unwrap() > 10., "{text}");
        // It is still a squat, with the thigh 20 degrees above level at the bottom.
        let hips = |i: usize| samples[i].frame.heads()[2][2];
        assert!(hips(30) < 0.64 * hips(0), "{text} {}", hips(30) / hips(0));
        // The solver earns the result. Without it the same keys fall over.
        clip.balance = false;
        assert!(load(&b, &clip, &[]).unsupported_samples > 0, "{text}");
        assert!(
            clip.sample(&b, 24)
                .unwrap()
                .1
                .least_balance_margin_mm
                .is_none()
        );
    }
    let mut lifted = Clip::preset("squat", 2.).unwrap();
    for key in &mut lifted.keys {
        key.pose.support = Support::Left;
    }
    assert_eq!(lifted.validate().unwrap_err().code, "invalid_clip");
}

#[test]
fn a_carried_mass_shifts_and_mirrors() {
    let b = fit(EXAMPLE_ADULT);
    let mut pose = Pose::preset("stand").unwrap();
    pose.edit("elbow=80").unwrap();
    let still = between(pose.clone(), pose.clone(), 1.);
    let with = |carried: &[Carry]| load(&b, &still, carried);
    let one = |side| with(&[Carry { side, mass_kg: 10. }]);
    let (none, left, right) = (with(&[]), one(Side::Left), one(Side::Right));
    let x = |r: &LoadReport| r.history[3].center_of_pressure_m.unwrap()[0];
    let hand = b
        .hand_m(&b.pose(&pose).unwrap(), Side::Left, Site::Palm)
        .unwrap();
    let mass = b.person().request.mass_kg;
    let want = (x(&none) * mass + hand[0] * 10.) / (mass + 10.);
    assert!((x(&left) - want).abs() < 1e-9);
    assert!((x(&left) + x(&right)).abs() < 2e-3);
    assert!(left.history[3].left_share.unwrap() > 0.55);
    let elbow = |r: &LoadReport, n: &str| joint(r, n).peak_moment_nm;
    // Forearm length times ten kilograms dominates the loaded elbow.
    assert!(elbow(&left, "left.elbow") > elbow(&none, "left.elbow") + 15.);
    assert!((elbow(&left, "right.elbow") - elbow(&none, "right.elbow")).abs() < 1e-9);
    assert!((elbow(&left, "waist") / elbow(&right, "waist") - 1.).abs() < 0.03);
    let twice = [Carry {
        side: Side::Left,
        mass_kg: 1.,
    }; 2];
    assert!(b.loads(&still, 30, &twice, || Ok(())).is_err());
    let heavy = [Carry {
        side: Side::Left,
        mass_kg: f64::NAN,
    }];
    assert!(b.loads(&still, 30, &heavy, || Ok(())).is_err());
}

#[test]
fn a_seat_shows_up_as_missing_support() {
    let b = fit("26y woman 165cm 60kg");
    let seated = Pose::preset("seated").unwrap();
    let r = load(&b, &between(seated.clone(), seated, 1.), &[]);
    assert_eq!(r.unsupported_samples, r.samples);
    assert!(r.least_margin_m.unwrap() < -0.05);
}

#[test]
fn a_lopsided_load_and_a_sunken_foot_are_flagged() {
    let b = fit("26y woman 165cm 60kg");
    let stand = Pose::preset("stand").unwrap();
    let still = |p: &Pose| between(p.clone(), p.clone(), 1.);
    let heavy = [Carry {
        side: Side::Left,
        mass_kg: 80.,
    }];
    // All the weight goes to the left foot, but the right one still touches. The split
    // stays an assumption.
    let r = load(&b, &still(&stand), &heavy);
    assert!(r.history.iter().all(|s| s.left_share == Some(1.)));
    assert!(!joint(&r, "left.knee").determinate && !joint(&r, "right.knee").determinate);
    assert!(joint(&r, "left.elbow").determinate);
    assert!(r.sole_penetration_m < 0.002);
    // The left ankle is planted and its knee bends, so the straight right leg sinks.
    let mut bent = stand;
    bent.support = Support::Left;
    for edit in ["left.knee=50", "left.hip=25", "left.ankle=25"] {
        bent.edit(edit).unwrap();
    }
    let r = load(&b, &still(&bent), &[]);
    assert!(r.sole_penetration_m > 0.03, "{}", r.sole_penetration_m);
    // On one foot nothing is split.
    let mut lifted = Pose::preset("stand").unwrap();
    lifted.support = Support::Left;
    lifted.edit("right.knee=60").unwrap();
    let r = load(&b, &still(&lifted), &[]);
    assert!(joint(&r, "left.knee").determinate, "{r:?}");
}

#[test]
fn walking_keeps_its_weight_and_its_pressure_on_the_feet() {
    // With its pelvis on a fixed path, the adult example needed the centre of pressure
    // outside the feet in 43 of 61 samples, up to 32 cm away.
    for text in [EXAMPLE_ADULT, EXAMPLE_CHILD, "26y woman 165cm 60kg"] {
        let b = fit(text);
        let (clip, gait) = Clip::walk(&b, None, 2. * 1.05, 60).unwrap();
        let r = b.loads(&clip, 60, &[], || Ok(())).unwrap();
        // Force averages to body weight over whole strides, whatever the pattern inside.
        let n = (gait.stride_s * 60.).round() as usize;
        let weight = b.person().request.mass_kg * GRAVITY_M_S2;
        let mean = r.history[6..6 + n]
            .iter()
            .map(|s| s.force_n[2])
            .sum::<f64>()
            / (n as f64 * weight);
        assert!((mean - 1.).abs() < 0.05, "{mean}");
        let stride = &r.history[6..6 + n];
        let outside = stride
            .iter()
            .filter(|s| s.margin_m.is_none_or(|m| m < 0.))
            .count();
        assert!(outside <= 3, "{text} {outside} of {n}");
        let least = stride.iter().filter_map(|s| s.margin_m).fold(1., f64::min);
        assert!(least > -0.05, "{text} {least}");
        // Weight passes fully from one foot to the other.
        let shares: Vec<f64> = r.history.iter().filter_map(|s| s.left_share).collect();
        assert!(shares.contains(&1.) && shares.contains(&0.));
    }
}

#[test]
fn a_fast_child_walk_stays_physical() {
    // Near this speed the balance correction once swung the pelvis from side to side, and
    // the loads called for friction of eight times the weight.
    let b = fit(EXAMPLE_CHILD);
    let (clip, _) = Clip::walk(&b, Some(1.28), 2.5, 60).unwrap();
    let r = load(&b, &clip, &[]);
    assert!(r.required_friction < 1., "{}", r.required_friction);
}

#[test]
fn sparse_linear_keys_have_no_acceleration() {
    let b = fit(EXAMPLE_CHILD);
    let mut clip = Clip::preset("squat", 2.).unwrap();
    clip.easing = Easing::Linear;
    assert_eq!(
        b.loads(&clip, 30, &[], || Ok(())).unwrap_err().code,
        "invalid_clip"
    );
    let stopped = b.loads(&Clip::preset("squat", 2.).unwrap(), 30, &[], || {
        Err(Error::new("cancelled", "stopped", "retry"))
    });
    assert_eq!(stopped.unwrap_err().code, "cancelled");
}

#[test]
fn a_leg_takes_the_same_moment_from_the_ground_as_from_the_trunk() {
    // The ground also has to twist the soles. That twist was once left out, so the moments of
    // a standing leg did not balance the trunk above it.
    for text in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
        let b = fit(text);
        let on_left = |edit: &str| {
            let mut p = Pose::preset("stand").unwrap();
            p.support = Support::Left;
            p.edit("right.knee=60").unwrap();
            p.edit(edit).unwrap();
            p
        };
        let clip = between(on_left("twist=-40"), on_left("twist=40"), 0.6);
        let r = load(&b, &clip, &[]);
        let solver = Solver::new(&b, &clip, &[]).unwrap();
        for (name, at, _, leg) in &STANDING[..3] {
            let j = joint(&r, name);
            assert!(j.determinate, "{name}");
            let now = solver.instant(j.time_s).unwrap();
            let above: Vec<usize> = (0..now.parts.len()).filter(|i| !leg.contains(i)).collect();
            let from_trunk = mul(needed(&now.parts, &above, now.frame.heads[*at]), -1.);
            let gap = length(sub(from_trunk, j.moment_nm));
            assert!(gap < 1e-9 * j.peak_moment_nm, "{text} {name} {gap}");
        }
        // There has to be a twist to miss.
        let twist = r
            .history
            .iter()
            .flat_map(|s| &s.feet)
            .fold(0_f64, |m, f| m.max(f.twist_nm.abs()));
        assert!(
            twist > 0.05 * joint(&r, "left.hip").peak_moment_nm,
            "{twist}"
        );
        // Both feet together carry the whole push.
        let (walk, _) = Clip::walk(&b, None, 1.05, 60).unwrap();
        for s in load(&b, &walk, &[]).history {
            let Some(p) = s.center_of_pressure_m else {
                continue;
            };
            let up: f64 = s.feet.iter().map(|f| f.force_n[2]).sum();
            assert!((up - s.force_n[2]).abs() < 1e-9 * up, "{s:?}");
            for c in 0..2 {
                let at: f64 = s.feet.iter().map(|f| f.point_m[c] * f.force_n[2]).sum();
                assert!((at / up - p[c]).abs() < 1e-9, "{s:?}");
            }
        }
    }
}
