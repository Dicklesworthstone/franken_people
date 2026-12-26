//! Check the public clip and surface APIs together. Ground here is a
//! kinematic constraint. It supplies no measurement of pressure or friction.
#![forbid(unsafe_code)]
use franken_people::{Body, Clip, EXAMPLE_ADULT, EXAMPLE_CHILD, Easing, controls, parse};

#[test]
fn squat_descends_and_retraces_every_control_without_overshoot() {
    let mut clip = Clip::preset("squat", 2.5).unwrap();
    for easing in [Easing::Smooth, Easing::Linear] {
        clip.easing = easing;
        let high = &clip.keys[0].pose;
        let low = &clip.keys[1].pose;
        let mut previous = high.clone();
        for step in 0..=100 {
            let t = 1.25 * f64::from(step) / 100.;
            let down = clip.at(t).unwrap();
            let up = clip.at(2.5 - t).unwrap();
            for control in controls() {
                let name = &control.name;
                let a = high.angle(name);
                let b = low.angle(name);
                let angle = down.angle(name);
                assert!((a.min(b)..=a.max(b)).contains(&angle), "{name} {t}");
                assert!((angle - previous.angle(name)) * (b - a) >= 0., "{name} {t}");
                assert!((angle - up.angle(name)).abs() < 1e-10, "{name} {t}");
                assert!((control.min_deg..=control.max_deg).contains(&angle));
            }
            previous = down;
        }
    }
}

#[test]
fn timed_keys_include_every_endpoint_and_refuse_bad_time_grids() {
    let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
    let mut clip = Clip::preset("squat", 2.5).unwrap();
    clip.keys[1].time_s = 0.327;
    clip.keys[2].time_s = 1.13;
    // Glances and blinks come on top of the authored keys. This checks the keys alone.
    clip.look = None;
    for balance in [false, true] {
        clip.balance = balance;
        for fps in [1, 13] {
            let (samples, report) = clip.sample(&body, fps).unwrap();
            assert_eq!(report.kind, "authored_kinematic");
            assert_eq!(report.samples, samples.len());
            assert_eq!(report.duration_s, 1.13);
            for key in &clip.keys {
                let mut at = samples.iter().filter(|s| s.time_s == key.time_s);
                let frame = &at.next().unwrap().frame;
                assert!(at.next().is_none());
                // Authored keys are exact. The optional balance solve acts
                // after interpolation, including on both endpoints.
                assert_eq!(clip.at(key.time_s).unwrap(), key.pose);
                let resolved = clip.pose_at(&body, key.time_s).unwrap();
                if !balance {
                    assert_eq!(resolved, key.pose);
                }
                assert_eq!(frame.heads(), body.pose(&resolved).unwrap().heads());
            }
            assert!(samples.windows(2).all(|w| w[0].time_s < w[1].time_s));
            assert_eq!(
                samples[0].frame.heads(),
                samples.last().unwrap().frame.heads()
            );
        }
    }
    // At 1 fps even a clip shorter than a refresh period needs its two ends.
    let mut hold = clip.clone();
    hold.keys.truncate(2);
    assert_eq!(hold.sample(&body, 1).unwrap().0.len(), 2);
    hold.keys.truncate(1);
    assert!(hold.sample(&body, 1).is_err());
    for end in [0.1, 0.327, 0.3275, f64::NAN] {
        clip.keys[2].time_s = end;
        assert!(clip.sample(&body, 12).is_err());
    }
    let too_long = Clip::preset("squat", 8.).unwrap();
    assert_eq!(
        too_long.sample(&body, 240).unwrap_err().code,
        "too_many_frames"
    );
}

#[test]
fn both_planted_soles_return_to_ground_and_detect_an_ankle_change() {
    for input in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
        let body = Body::fit(&parse(input).unwrap()).unwrap();
        let clip = Clip::preset("squat", 2.5).unwrap();
        let (samples, report) = clip.sample(&body, 24).unwrap();
        assert_eq!(samples.len(), 61);
        assert!(report.peak_contact_slip_m_s < 0.01);
        for sign in [-1., 1.] {
            let sole: Vec<_> = body
                .vertices()
                .iter()
                .enumerate()
                .filter_map(|(i, p)| (sign * p[0] > 0. && p[2] < 0.004).then_some(i))
                .collect();
            assert!(!sole.is_empty());
            for k in [0, 15, 30, 45, 60] {
                let posed = body.skin_frame(&samples[k].frame).unwrap();
                let floor = sole
                    .iter()
                    .map(|&i| posed[i][2])
                    .fold(f64::INFINITY, f64::min);
                assert!(floor.abs() < 1e-6, "frame {k} side {sign}: {floor}");
            }
            let mut changed = clip.clone();
            let left = sign > 0.;
            let key = if left { "left.ankle" } else { "right.ankle" };
            changed.keys[1].pose.set(key, 8.).unwrap();
            let (_, damaged) = changed.sample(&body, 24).unwrap();
            let drift = if left {
                damaged.peak_left_foot_drift_m
            } else {
                damaged.peak_right_foot_drift_m
            };
            assert!(drift > 0.02, "missed {key} displacement {drift}");
        }
    }
}
