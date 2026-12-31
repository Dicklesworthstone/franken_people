//! Kinematic checks for independent control endpoints on two body sizes.
//! These tests do not establish joint clearance or attainable motion.
#![forbid(unsafe_code)]
use franken_people::{
    Body, EXAMPLE_ADULT, EXAMPLE_CHILD, Point, Pose, Side, Support, controls, parse,
};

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
            let maximum = match name {
                "left.elbow" => body.elbow_limit(Side::Left).max_deg,
                "right.elbow" => body.elbow_limit(Side::Right).max_deg,
                _ => control.max_deg,
            };
            // A fitted stop can precede the last point on the control lattice.
            // Check the refusal there and the complete rig at the actual stop.
            assert!(maximum <= control.max_deg);
            if maximum < control.max_deg {
                let mut beyond = start.clone();
                beyond.set(name, control.max_deg).unwrap();
                let err = body.pose(&beyond).unwrap_err();
                assert_eq!(err.code, "joint_limit");
                assert!(err.message.contains(name) && err.message.contains("contact"));
            }
            for endpoint in [control.min_deg, maximum] {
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
                if name.ends_with(".knee")
                    || name.ends_with(".hip")
                    || name.ends_with(".shoulder")
                    || name.ends_with(".elbow")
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

/// Intersect the skinned surface with sagittal planes on both sides. A
/// chin can fold through the throat while every joint is still in range.
/// The separate exported-mesh check covers triangles between these planes.
#[test]
fn wide_jaw_opening_keeps_the_submandibular_sections_simple() {
    fn side(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    }
    for request in ["36y man 160cm 100kg 38% body fat", EXAMPLE_CHILD] {
        let body = Body::fit(&parse(request).unwrap()).unwrap();
        let jaw = body.index("jaw").unwrap() as u8;
        let moving: Vec<_> = body
            .skin()
            .iter()
            .map(|row| {
                row.joints
                    .iter()
                    .zip(row.weights)
                    .any(|(&j, w)| j == jaw && w > 0.)
            })
            .collect();
        let triangles: Vec<_> = body
            .triangles()
            .iter()
            .copied()
            .filter(|f| f.iter().any(|&i| moving[i as usize]))
            .collect();
        for degrees in [0., 15., 24., 28., 30., 31., 32.] {
            let mut pose = Pose::default();
            pose.set("jaw", degrees).unwrap();
            let points = body.skin_frame(&body.pose(&pose).unwrap()).unwrap();
            for x in [-0.020, -0.012, -0.002, 0.002, 0.012, 0.020] {
                let mut segments = Vec::new();
                for &f in &triangles {
                    let [a, b, c] = f.map(|i| points[i as usize]);
                    let mut cuts = [(a, b), (b, c), (c, a)]
                        .into_iter()
                        .filter(|(p, q)| (p[0] > x) != (q[0] > x))
                        .map(|(p, q)| {
                            let t = (x - p[0]) / (q[0] - p[0]);
                            [p[1] + t * (q[1] - p[1]), p[2] + t * (q[2] - p[2])]
                        });
                    if let (Some(p), Some(q)) = (cuts.next(), cuts.next()) {
                        segments.push((f, p, q));
                    }
                }
                assert!(!segments.is_empty(), "{request} x={x}");
                for (i, &(f, a, b)) in segments.iter().enumerate() {
                    for &(g, c, d) in &segments[..i] {
                        if side(a, b, c) * side(a, b, d) < 0. && side(c, d, a) * side(c, d, b) < 0.
                        {
                            // Neighbours share an endpoint up to interpolation roundoff.
                            assert!(
                                f.iter().any(|j| g.contains(j)),
                                "{request} jaw={degrees} x={x} crossing {f:?} {g:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}
