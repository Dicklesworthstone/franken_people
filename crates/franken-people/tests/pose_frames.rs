//! Kinematic checks for independent control endpoints on two body sizes.
//! These tests do not establish joint clearance or attainable motion.
#![forbid(unsafe_code)]
use franken_people::{Body, EXAMPLE_ADULT, EXAMPLE_CHILD, Point, Pose, Support, controls, parse};

fn distance(a: Point, b: Point) -> f64 {
    let [x, y, z] = std::array::from_fn(|i| a[i] - b[i]);
    x.hypot(y).hypot(z)
}

#[test]
fn individual_control_endpoints_keep_the_rig_connected() {
    for request in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
        let body = Body::fit(&parse(request).unwrap()).unwrap();
        let start = Pose {
            support: Support::Free,
            translation_m: [0.31, -0.24, 0.043],
            ..Pose::default()
        };
        let neutral = body.pose(&start).unwrap();
        for control in controls() {
            let name = control.name.as_str();
            let opposite = match name.split_once('.') {
                Some(("left", _)) => Some(".R"),
                Some(("right", _)) => Some(".L"),
                _ => None,
            };
            for endpoint in [control.min_deg, control.max_deg] {
                if endpoint == 0. {
                    continue;
                }
                let mut pose = start.clone();
                pose.set(name, endpoint).unwrap();
                let frame = body.pose(&pose).unwrap();
                assert_eq!(frame.shift_m(), start.translation_m);
                let mut moved = false;
                for (i, joint) in body.joints().iter().enumerate() {
                    let q = frame.orientation(i).unwrap();
                    let dot: f64 = q.iter().map(|v| v * v).sum();
                    assert!((dot - 1.).abs() < 1e-11, "{name}={endpoint} joint {i}");
                    let reference = neutral.orientation(i).unwrap();
                    let agreement: f64 = q.into_iter().zip(reference).map(|(x, y)| x * y).sum();
                    moved |= agreement.abs() < 1. - 1e-10;
                    if opposite.is_some_and(|suffix| joint.name.ends_with(suffix)) {
                        assert_eq!(q, reference, "{name}={endpoint} joint {i}");
                        assert_eq!(frame.heads()[i], neutral.heads()[i]);
                    }
                    if let Some(parent) = joint.parent {
                        let rest = distance(joint.head_m, body.joints()[parent].head_m);
                        let bent = distance(frame.heads()[i], frame.heads()[parent]);
                        assert!((rest - bent).abs() < 1e-11, "{name}={endpoint} joint {i}");
                    }
                }
                assert!(moved, "inactive {name}={endpoint} for {request}");
                // Exercise each nonlinear surface correction at its extremes
                // as well as the skeleton at every control limit.
                if name.ends_with(".knee") || name.ends_with(".hip") || name.ends_with(".shoulder")
                {
                    let skin = body.skin_frame(&frame).unwrap();
                    assert_eq!(skin.len(), body.vertices().len());
                    assert!(skin.iter().flatten().all(|x| x.is_finite()));
                }
            }
        }
    }
}

#[test]
fn hip_and_knee_have_opposite_sagittal_signs() {
    for request in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
        let body = Body::fit(&parse(request).unwrap()).unwrap();
        let start = Pose {
            support: Support::Free,
            ..Pose::default()
        };
        let straight = body.pose(&start).unwrap();
        for (side, suffix) in [("left", "L"), ("right", "R")] {
            let knee = body.index(&format!("lowerleg01.{suffix}")).unwrap();
            let ankle = body.index(&format!("foot.{suffix}")).unwrap();
            let mut thigh = start.clone();
            thigh.set(&format!("{side}.hip"), 60.).unwrap();
            let raised = body.pose(&thigh).unwrap();
            assert!(raised.heads()[knee][1] < straight.heads()[knee][1]);
            assert!(raised.heads()[knee][2] > straight.heads()[knee][2]);
            let mut leg = start.clone();
            leg.set(&format!("{side}.knee"), 60.).unwrap();
            let folded = body.pose(&leg).unwrap();
            assert_eq!(folded.heads()[knee], straight.heads()[knee]);
            assert!(folded.heads()[ankle][1] > straight.heads()[ankle][1]);
            assert!(folded.heads()[ankle][2] > straight.heads()[ankle][2]);
            thigh.set(&format!("{side}.hip"), 120.).unwrap();
            thigh.set(&format!("{side}.hip_out"), 45.).unwrap();
            assert_eq!(body.pose(&thigh).unwrap_err().code, "joint_limit");
        }
    }
}
