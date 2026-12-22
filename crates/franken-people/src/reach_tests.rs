use super::*;
use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, POSES, parse};

fn bodies() -> Vec<Body> {
    [
        EXAMPLE_ADULT,
        EXAMPLE_CHILD,
        "26y woman 165cm 60kg",
        "8y boy 128cm 26kg",
    ]
    .iter()
    .map(|d| Body::fit(&parse(d).unwrap()).unwrap())
    .collect()
}

#[test]
fn analytic_jacobian_matches_central_differences() {
    let body = &bodies()[0];
    let mut checked = 0;
    for pose in [
        "stand", "t-pose", "reach", "piano", "violin", "drive", "squat",
    ] {
        let mut base = Pose::preset(pose).unwrap();
        for edit in [
            "twist=17",
            "lean=-9",
            "wrist=21",
            "deviation=-8",
            "arm_twist=13",
        ] {
            base.edit(edit).unwrap();
        }
        for sites in [[Site::Palm, Site::Wrist], [Site::Index, Site::Palm]] {
            let goals: Vec<Goal> = [Side::Left, Side::Right]
                .into_iter()
                .zip(sites)
                .map(|(side, site)| Goal {
                    site,
                    palm: Some([0., -1., 0.2]),
                    ..Goal::new(side, [0.; 3])
                })
                .collect();
            let p = Problem::new(body, &base, &goals, true).unwrap();
            let q: Vec<f64> = p.dofs.iter().map(|d| base.angle(&d.key)).collect();
            let s = p.evaluate(q.clone()).unwrap();
            for (i, d) in p.dofs.iter().enumerate() {
                let h = 1e-3;
                // Bypass the range projection so a control at its stop still has two sides.
                let probe = |delta: f64| {
                    let mut q = q.clone();
                    q[i] += delta;
                    let frame = body.articulate(&p.pose(&q)).unwrap();
                    p.anchors
                        .iter()
                        .map(|a| {
                            (
                                frame.transform(body, a.joint, a.rest),
                                rot(frame.world[a.joint], a.palm),
                            )
                        })
                        .collect::<Vec<_>>()
                };
                let (a, b) = (probe(-h), probe(h));
                for k in 0..goals.len() {
                    let scale = 1. / (2. * h.to_radians());
                    let (linear, angular) = p.column(&s, d, k);
                    let want = mul(sub(b[k].0, a[k].0), scale);
                    assert!(
                        dist(linear, want) < 1e-6,
                        "{pose} {} goal {k}: {linear:?} against {want:?}",
                        d.key
                    );
                    let turned = mul(sub(b[k].1, a[k].1), scale);
                    assert!(
                        dist(cross(angular, p.palm_direction(&s, k)), turned) < 1e-6,
                        "{pose} {}",
                        d.key
                    );
                    checked += 1;
                }
            }
        }
    }
    assert_eq!(checked, 7 * 2 * 17 * 2);
}

#[test]
fn hands_return_to_positions_that_other_poses_prove_reachable() {
    let digits = ["index", "middle", "ring", "little", "thumb"];
    for body in bodies() {
        let stand = Pose::preset("stand").unwrap();
        let rest = body.pose(&stand).unwrap();
        for name in POSES {
            // Keep only the arms. The trunk and legs stay where the solve leaves them.
            let mut witness = Pose::preset(name).unwrap();
            witness.angles_deg.retain(|k, _| {
                k.split_once('.').is_some_and(|(_, k)| {
                    digits.contains(&k)
                        || [
                            "shoulder",
                            "abduct",
                            "arm_twist",
                            "elbow",
                            "pronate",
                            "wrist",
                            "deviation",
                        ]
                        .contains(&k)
                })
            });
            witness.support = stand.support;
            let shown = body.pose(&witness).unwrap();
            let mut start = stand.clone();
            for (k, v) in &witness.angles_deg {
                if digits.iter().any(|d| k.ends_with(d)) {
                    start.set(k, *v).unwrap();
                }
            }
            for site in [Site::Palm, Site::Wrist, Site::Index] {
                let goals: Vec<Goal> = [Side::Left, Side::Right]
                    .into_iter()
                    .map(|side| Goal {
                        site,
                        ..Goal::new(side, body.hand_m(&shown, side, site).unwrap())
                    })
                    .collect();
                let (pose, report) = body.reach_exact(&start, &goals, false).unwrap();
                assert!(!report.trunk_used);
                let frame = body.pose(&pose).unwrap();
                for g in &goals {
                    let miss = dist(body.hand_m(&frame, g.side, site).unwrap(), g.target_m);
                    assert!(miss < 5e-4, "{name} {site:?} {miss}");
                }
                for i in crate::rig::FOOT_STATIONS.into_iter().flatten() {
                    assert_eq!(frame.heads()[i], rest.heads()[i]);
                }
            }
        }
    }
}

#[test]
fn a_fixed_handle_suits_two_statures_until_it_is_too_high() {
    let all = bodies();
    let (adult, child) = (&all[0], &all[1]);
    let start = Pose::preset("stand").unwrap();
    let low = [Goal::new(Side::Right, [-0.16, -0.24, 0.66])];
    for body in [adult, child] {
        let (pose, report) = body.reach_exact(&start, &low, true).unwrap();
        assert!(report.goals[0].residual_mm < REACH_TOLERANCE_MM);
        let skin = body.skin_frame(&body.pose(&pose).unwrap()).unwrap();
        let nearest = skin
            .iter()
            .map(|&v| dist(v, low[0].target_m))
            .fold(f64::INFINITY, f64::min);
        // The palm site sits on the skin, so the posed surface has to meet the handle.
        assert!(nearest < 0.008, "{nearest}");
    }
    let high = [Goal::new(Side::Right, [-0.2, -0.3, 1.7])];
    assert!(adult.reach_exact(&start, &high, true).is_ok());
    let (pose, report) = child.reach(&start, &high, true).unwrap();
    assert!(!report.reached && report.trunk_used);
    pose.validate().unwrap();
    let e = child.reach_exact(&start, &high, true).unwrap_err();
    assert_eq!(e.code, "unreachable");
    let shown = report.goals[0].achieved_m.map(|v| format!("{v:.4}"));
    assert!(e.message.contains(&shown.join(",")), "{}", e.message);
}

#[test]
fn an_unreachable_target_ends_at_a_local_optimum_inside_the_limits() {
    let body = &bodies()[0];
    let base = Pose::preset("stand").unwrap();
    for target in [[0.4, -2.5, 1.3], [-1.9, 0.1, 1.5], [0.2, 0.9, 2.6]] {
        let goal = [Goal {
            site: Site::Wrist,
            ..Goal::new(Side::Left, target)
        }];
        let p = Problem::new(body, &base, &goal, true).unwrap();
        let s = p.run().unwrap().state;
        let best = p.residuals(&s)[0];
        assert!(best > REACH_TOLERANCE_MM);
        let mut seed = 17_u64;
        for _ in 0..4000 {
            let near =
                s.q.iter()
                    .map(|v| {
                        seed ^= seed << 13;
                        seed ^= seed >> 7;
                        seed ^= seed << 17;
                        v + ((seed >> 11) as f64 / (1_u64 << 53) as f64 - 0.5) * 3.
                    })
                    .collect();
            let near = p.residuals(&p.evaluate(near).unwrap())[0];
            assert!(near > best - 0.5, "{target:?} {near} beats {best}");
        }
    }
    // Restarts across the whole range find nothing closer to a low midline target.
    let goal = [Goal::new(Side::Left, [0.05, -0.3, 0.872])];
    let p = Problem::new(body, &base, &goal, false).unwrap();
    let best = p.residuals(&p.run().unwrap().state)[0];
    assert!(best > 2.);
    let mut seed = 91_u64;
    for _ in 0..40 {
        let q = p
            .dofs
            .iter()
            .map(|d| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                d.min + (d.max - d.min) * ((seed >> 11) as f64 / (1_u64 << 53) as f64)
            })
            .collect();
        let other = p.residuals(&p.descend(q, false).unwrap().state)[0];
        assert!(other > best - 0.01, "{other} beats {best}");
    }
    // A target straight ahead at shoulder height leaves only the arm length to spare.
    let shoulder = body.pose(&base).unwrap().heads()[50];
    let arm = dist(body.joints[50].head_m, body.joints[52].head_m)
        + dist(body.joints[52].head_m, body.joints[54].head_m);
    let ahead = [Goal {
        site: Site::Wrist,
        ..Goal::new(Side::Left, add(shoulder, [0., -3., 0.]))
    }];
    let (pose, report) = body.reach(&base, &ahead, false).unwrap();
    assert!(!report.reached && pose.angle("left.elbow") < 1.);
    let short = report.goals[0].residual_mm - (3. - arm) * 1000.;
    assert!(short.abs() < 60., "{short}");
    assert!(report.active_limits.iter().any(|k| k == "left.elbow") || report.condition > 100.);
}

#[test]
fn mirrored_targets_give_mirrored_arms() {
    for body in bodies() {
        let base = Pose::preset("stand").unwrap();
        let rest = body.bind_frame();
        let [l, r] = [Side::Left, Side::Right].map(|s| body.hand_m(&rest, s, Site::Palm).unwrap());
        assert!(dist(l, [-r[0], r[1], r[2]]) < 1e-3, "{l:?} {r:?}");
        for target in [[0.3, -0.35, 1.0], [0.05, -0.3, 0.9], [0.5, -0.05, 0.8]] {
            let target = mul(target, body.report().height_m / 1.8);
            // The rig mirrors exactly. The palm rests on skin vertices that do not.
            let goal = |side: Side, x: f64| Goal {
                site: Site::Wrist,
                ..Goal::new(side, [x, target[1], target[2]])
            };
            let (left, right) = (goal(Side::Left, target[0]), goal(Side::Right, -target[0]));
            let solve = |goals: &[Goal]| body.reach(&base, goals, false).unwrap();
            let (a, near) = solve(std::slice::from_ref(&left));
            let (b, far) = solve(std::slice::from_ref(&right));
            let (both, _) = solve(&[left, right]);
            // The low midline target sits just past the limits of the taller builds.
            assert!((near.goals[0].residual_mm - far.goals[0].residual_mm).abs() < 0.01);
            for key in ["shoulder", "abduct", "arm_twist", "elbow"] {
                let l = a.angle(&format!("left.{key}"));
                assert!((l - b.angle(&format!("right.{key}"))).abs() < 0.05, "{key}");
                if near.reached {
                    assert!(
                        (l - both.angle(&format!("left.{key}"))).abs() < 0.05,
                        "{key}"
                    );
                }
            }
        }
    }
}

#[test]
fn small_target_changes_make_small_pose_changes() {
    let body = &bodies()[0];
    let base = Pose::preset("reach").unwrap();
    // Cross the midline, then pass near the shoulder toward full extension.
    for (from, to) in [
        ([0.45, -0.45, 1.1], [-0.08, -0.45, 1.21]),
        ([0.2, -0.3, 1.2], [0.25, -0.62, 1.45]),
    ] {
        let mut last: Option<Pose> = None;
        for i in 0..=120 {
            let goal = [Goal::new(Side::Left, mix(from, to, f64::from(i) / 120.))];
            let (pose, _) = body.reach_exact(&base, &goal, false).unwrap();
            if let Some(old) = &last {
                for (k, v) in &pose.angles_deg {
                    let change = v - old.angle(k);
                    assert!(change.abs() < 6., "step {i} {k} {change}");
                }
            }
            last = Some(pose);
        }
    }
}

#[test]
fn palms_and_elbows_follow_their_directions() {
    let body = &bodies()[0];
    let base = Pose::preset("stand").unwrap();
    let goal = Goal::new(Side::Right, [-0.22, -0.38, 1.1]);
    for palm in [[0., 0., -1.], [1., 0., 0.]] {
        let goal = Goal {
            palm: Some(palm),
            ..goal.clone()
        };
        let (_, report) = body.reach_exact(&base, &[goal], true).unwrap();
        assert!(report.goals[0].palm_error_deg.unwrap() < 1., "{palm:?}");
    }
    let elbow = |pole: Point| {
        let goal = Goal {
            elbow: Some(pole),
            ..goal.clone()
        };
        let (pose, _) = body.reach_exact(&base, &[goal], false).unwrap();
        body.pose(&pose).unwrap().heads()[78]
    };
    let (out, tucked) = (elbow([-1., 0., 0.]), elbow([0., 0., -1.]));
    assert!(
        out[0] < tucked[0] - 0.03 && tucked[2] < out[2],
        "{out:?} {tucked:?}"
    );
}

#[test]
fn malformed_targets_are_refused() {
    let body = &bodies()[1];
    let base = Pose::preset("stand").unwrap();
    let good = Goal::new(Side::Left, [0.1, -0.2, 0.6]);
    let mut nan = good.clone();
    nan.target_m[1] = f64::NAN;
    let mut flat = good.clone();
    flat.palm = Some([0.; 3]);
    for bad in [
        vec![],
        vec![nan],
        vec![flat],
        vec![good.clone(), good.clone()],
    ] {
        assert!(body.reach(&base, &bad, true).is_err());
    }
    let mut broken = base.clone();
    broken.angles_deg.insert("left.elbow".into(), -5.);
    assert_eq!(
        body.reach(&broken, &[good], true).unwrap_err().code,
        "joint_limit"
    );
    let extra = r#"{"side":"left","target_m":[0,0,1],"speed":2}"#;
    assert!(serde_json::from_str::<Goal>(extra).is_err());
}

/// Far targets press the arm against its limits, alone or combined. The arm has to slide
/// along them to the closest pose. It used to stop up to 22 mm short.
#[test]
fn far_targets_slide_along_the_shoulder_limits_to_the_closest_pose() {
    let base = Pose::preset("stand").unwrap();
    let mut seed = 5_u64;
    let mut unit = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1_u64 << 53) as f64
    };
    let mut combined = 0;
    for body in &bodies()[..2] {
        for _ in 0..16 {
            let target = [4. * unit() - 2., 4. * unit() - 2., 0.2 + 2.6 * unit()];
            let goal = [Goal {
                site: Site::Wrist,
                ..Goal::new(Side::Left, target)
            }];
            let p = Problem::new(body, &base, &goal, true).unwrap();
            let s = p.run().unwrap().state;
            let best = p.residuals(&s)[0];
            if best < 5. {
                continue;
            }
            let (lift, lateral) = (s.q[0], s.q[1]);
            combined +=
                usize::from(lift > 0. && lateral > 0. && envelope(lift, lateral) > 1. - 1e-6);
            let (mut q, mut low, mut size) = (s.q.clone(), best, 3.);
            for k in 1..=900 {
                let near = q.iter().map(|v| v + (unit() - 0.5) * size).collect();
                let near = p.evaluate(near).unwrap();
                let r = p.residuals(&near)[0];
                if r < low {
                    (low, q) = (r, near.q);
                }
                if k % 225 == 0 {
                    size *= 0.4;
                }
            }
            // A millimetre allows for flat valleys, where the spine can turn 15 degrees for less.
            assert!(best - low < 1., "{target:?} {best} could be {low}");
        }
    }
    assert!(combined > 8, "{combined}");
}
