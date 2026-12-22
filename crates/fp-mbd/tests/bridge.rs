//! The solver must hold the same person: same mass, same directions, same weight on its joints.
use fp_mbd::{Person, Whole};
use franken_people::{
    Body, Frame, GRAVITY_M_S2, POSES, Pose, Segment, Side, Support, controls, parse,
};
use fs_ga::{Quat, Se3, Vec3, Wrench};
use fs_mbd::articulated::{
    BaseState, forward_dynamics, forward_kinematics, inverse_dynamics, tree_momentum,
};
use std::collections::BTreeMap;

const MAN: &str = "28y man 178cm 78kg";

/// Different masses on the two sides, so that no swapped side or axis can pass.
fn lopsided() -> BTreeMap<String, f64> {
    [
        ("left.thigh", 13.),
        ("right.thigh", 9.),
        ("right.hand", 1.4),
        ("left.foot", 2.),
    ]
    .map(|(k, v)| (k.to_owned(), v))
    .into()
}

fn posed(body: &Body, angles: &[(&str, f64)]) -> Frame {
    let mut pose = Pose {
        support: Support::Free,
        ..Pose::default()
    };
    for (name, degrees) in angles {
        pose.set(name, *degrees).unwrap();
    }
    body.pose(&pose).unwrap()
}

fn floor() -> BaseState {
    BaseState::stationary(Se3::identity())
}

fn link(solver: &Person, name: &str) -> usize {
    let mut links = solver.model.links().iter();
    links.position(|l| l.name() == name).unwrap()
}

/// Read mass, centre and inertia back from the momentum the solver gives a rigid motion.
fn from_momentum(solver: &Person, frame: &Frame) -> Whole {
    let q = solver.position(frame).unwrap();
    let momentum = |speed: Vec3, spin: Vec3| {
        let mut v = vec![0.; solver.model.dof_count()];
        v[..6].copy_from_slice(&[speed.x, speed.y, speed.z, spin.x, spin.y, spin.z]);
        tree_momentum(&solver.model, floor(), &q, &v, 0).unwrap()
    };
    let unit = |i: usize| {
        let mut e = [0.; 3];
        e[i] = 1.;
        Vec3::new(e[0], e[1], e[2])
    };
    let mass_kg = momentum(unit(0), Vec3::new(0., 0., 0.))
        .linear_momentum_world
        .x;
    let root = Vec3::new(q[0], q[1], q[2]);
    let mut com_m = [0.; 3];
    let mut inertia_kg_m2 = [[0.; 3]; 3];
    for k in 0..3 {
        // Turn about the world's origin. The pelvis is upright here, so its axes are the
        // world's.
        let m = momentum(unit(k).cross(root), unit(k));
        let l = m.angular_momentum_world;
        for (r, value) in [l.x, l.y, l.z].into_iter().enumerate() {
            inertia_kg_m2[r][k] = value;
        }
        // The momentum is m w x c. A turn about k moves the next axis by -c of the one after.
        let p = m.linear_momentum_world;
        com_m[(k + 2) % 3] = -[p.x, p.y, p.z][(k + 1) % 3] / mass_kg;
    }
    Whole {
        mass_kg,
        com_m,
        inertia_kg_m2,
    }
}

#[test]
fn mass_centre_and_inertia_survive_and_a_swapped_side_does_not() {
    let body = Body::fit(&parse(MAN).unwrap()).unwrap();
    let solver = Person::new(&body, &body.mass_model_with(&lopsided()).unwrap()).unwrap();
    // Each of these controls acts through one joint, so the reduction adds no error.
    let bent = [
        ("left.hip", 70.),
        ("left.hip_out", 20.),
        ("left.turnout", 15.),
        ("left.knee", 95.),
        ("right.ankle", -20.),
        ("right.elbow", 80.),
        ("right.wrist", 30.),
        ("left.abduct", 15.),
    ];
    for frame in [posed(&body, &[]), posed(&body, &bent)] {
        let rig = solver.rig_whole(&frame).unwrap();
        for held in [
            solver.solver_whole(&frame).unwrap(),
            from_momentum(&solver, &frame),
        ] {
            let gap = held.gap(&rig);
            assert!(gap.iter().all(|g| *g < 1e-9), "{gap:?}");
        }
        let mut swapped = lopsided();
        swapped.insert("left.thigh".into(), 9.);
        swapped.insert("right.thigh".into(), 13.);
        let wrong = Person::new(&body, &body.mass_model_with(&swapped).unwrap()).unwrap();
        let gap = from_momentum(&wrong, &frame).gap(&rig);
        assert!(gap[0] < 1e-9 && gap[1] > 1e-3 && gap[2] > 1e-2, "{gap:?}");
    }
}

/// Which way the centre of a segment moves in the solver when one control grows. These are
/// facts of anatomy. None of them is read from the rig.
#[test]
fn every_kept_control_moves_the_solver_the_way_its_name_says() {
    const LEFT: [f64; 3] = [1., 0., 0.];
    const FRONT: [f64; 3] = [0., -1., 0.];
    const BACK: [f64; 3] = [0., 1., 0.];
    const UP: [f64; 3] = [0., 0., 1.];
    const DOWN: [f64; 3] = [0., 0., -1.];
    let body = Body::fit(&parse(MAN).unwrap()).unwrap();
    let solver = Person::new(&body, &body.mass_model().unwrap()).unwrap();
    let still = vec![0.; solver.model.dof_count()];
    let placed = |angles: &[(&str, f64)], name: &str| {
        let q = solver.position(&posed(&body, angles)).unwrap();
        let i = link(&solver, name);
        let com = solver.model.links()[i].inertia().center_of_mass();
        forward_kinematics(&solver.model, floor(), &q, &still)
            .unwrap()
            .world_from_link[i]
            .transform_point(com)
            .unwrap()
    };
    // Control, an angle already held, the segment watched and where it goes.
    let mut cases = vec![
        ("pelvis".to_owned(), vec![], "head".to_owned(), FRONT),
        ("pelvis_list".into(), vec![], "head".into(), LEFT),
        ("pelvis_turn".into(), vec![], "left.hand".into(), BACK),
        ("spine".into(), vec![], "head".into(), FRONT),
        ("lean".into(), vec![], "head".into(), LEFT),
        ("twist".into(), vec![], "left.hand".into(), BACK),
        ("neck".into(), vec![], "head".into(), FRONT),
        // Looking down first puts the centre of the head in front of the neck.
        (
            "gaze".into(),
            vec![("neck".to_owned(), 40.)],
            "head".into(),
            LEFT,
        ),
    ];
    for (side, out, inward) in [
        ("left", LEFT, [-1., 0., 0.]),
        ("right", [-1., 0., 0.], LEFT),
    ] {
        for (control, held, segment, way) in [
            ("hip", vec![], "shank", FRONT),
            ("hip_out", vec![], "shank", out),
            ("turnout", vec![("hip", 60.)], "thigh", out),
            ("knee", vec![], "foot", BACK),
            ("ankle", vec![], "foot", UP),
            ("shoulder", vec![], "hand", FRONT),
            ("abduct", vec![], "hand", out),
            ("arm_twist", vec![("elbow", 90.)], "hand", out),
            ("elbow", vec![], "hand", FRONT),
            ("wrist", vec![], "hand", inward),
            // The thumb points forwards in the zero pose.
            ("deviation", vec![], "hand", FRONT),
            // A bent wrist follows the palm as it turns down.
            (
                "pronate",
                vec![("elbow", 90.), ("wrist", 60.)],
                "hand",
                DOWN,
            ),
        ] {
            let on = |name: &str| format!("{side}.{name}");
            let held = held.into_iter().map(|(k, v)| (on(k), v)).collect();
            cases.push((on(control), held, on(segment), way));
        }
    }
    for (control, held, segment, way) in &cases {
        let held: Vec<(&str, f64)> = held.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        let mut moved = held.clone();
        moved.push((control, 5.));
        let step = placed(&moved, segment) - placed(&held, segment);
        let along = step.dot(Vec3::new(way[0], way[1], way[2]));
        assert!(
            step.norm() > 1e-3 && along > 0.7 * step.norm(),
            "{control} moves {segment} by {step:?}, expected along {way:?}"
        );
    }
    for c in &solver.kept {
        assert!(
            cases.iter().any(|t| t.0 == c.control),
            "{} is untested",
            c.control
        );
    }
    assert_eq!(solver.kept.len() + solver.dropped.len(), controls().len());
    for name in ["jaw", "eyes", "left.toes", "right.index.pip"] {
        assert!(solver.dropped.contains(&name), "{name}");
    }
}

/// The solver has no collarbones, one joint for the spine and one for the neck, and a forearm
/// that keeps still when the palm turns. Everything else must sit exactly where the rig puts it.
#[test]
fn the_reduced_spine_and_shoulders_stay_close_to_the_rig() {
    for desc in [
        MAN,
        "26y woman 165cm 60kg",
        "8y boy 128cm 20kg",
        "40y man 178cm 130kg",
    ] {
        let body = Body::fit(&parse(desc).unwrap()).unwrap();
        let solver = Person::new(&body, &body.mass_model().unwrap()).unwrap();
        for name in POSES {
            let frame = body.pose(&Pose::preset(name).unwrap()).unwrap();
            for l in solver.lumping(&frame).unwrap() {
                let part = l.link.rsplit('.').next().unwrap();
                let (offset, turn) = match part {
                    "torso" => (0.0015, 0.),
                    "head" => (0.006, 0.),
                    // Raising an arm lifts the collarbone, by 7 cm at most in these people.
                    "upper_arm" | "hand" => (0.075, 0.),
                    "forearm" => (0.075, 40_f64.to_radians()),
                    _ => (0., 0.),
                };
                assert!(
                    l.offset_m < offset + 1e-9 && l.turn_rad < turn + 1e-7,
                    "{desc} {name} {l:?}"
                );
            }
            let gap = solver
                .solver_whole(&frame)
                .unwrap()
                .gap(&solver.rig_whole(&frame).unwrap());
            assert!(gap[0] < 1e-9 && gap[1] < 0.007, "{desc} {name} {gap:?}");
        }
    }
}

/// A person held still by the pelvis. The root carries the weight. The knee carries the moment
/// of the shank and the foot, worked out here from the rig.
#[test]
fn a_still_person_weighs_what_the_rig_weighs() {
    let body = Body::fit(&parse(MAN).unwrap()).unwrap();
    let mass = body.mass_model_with(&lopsided()).unwrap();
    let solver = Person::new(&body, &mass).unwrap();
    let frame = posed(&body, &[("left.hip", 60.), ("left.knee", 20.)]);
    let still = vec![0.; solver.model.dof_count()];
    let force = inverse_dynamics(
        &solver.model,
        floor(),
        &solver.position(&frame).unwrap(),
        &still,
        &still,
        Vec3::new(0., 0., -GRAVITY_M_S2),
        &vec![Wrench::default(); solver.model.link_count()],
    )
    .unwrap()
    .generalized_force;
    let weight = mass.mass_kg * GRAVITY_M_S2;
    assert!((force[2] - weight).abs() < 1e-9 * weight, "{}", force[2]);
    let knee = frame.landmark(&body, "left.knee").unwrap().head_m;
    // The axis of the knee is +X, so only the distance in front of it matters.
    let moment: f64 = mass
        .segments
        .iter()
        .filter(|s| s.side == Some(Side::Left))
        .filter_map(|s| match s.name {
            "shank" => Some((s, "left.knee")),
            "foot" => Some((s, "left.ankle")),
            _ => None,
        })
        .map(|(s, joint)| {
            let i = body.index(joint).unwrap();
            let [x, y, z, w] = frame.orientation(i).unwrap();
            let [a, b, c] = s.com_from_joint_m;
            let arm = Quat { w, x, y, z }.rotate(Vec3::new(a, b, c));
            s.mass_kg * GRAVITY_M_S2 * (arm.y + frame.heads()[i][1] - knee[1])
        })
        .sum();
    let at = solver.model.dof_adr(link(&solver, "left.shank")).unwrap();
    assert!(moment.abs() > 5., "{moment}");
    assert!(
        (force[at] - moment).abs() < 1e-9 * weight,
        "{} N m for {moment}",
        force[at]
    );
}

#[test]
fn the_solver_refuses_a_knee_past_its_stop() {
    let body = Body::fit(&parse(MAN).unwrap()).unwrap();
    let solver = Person::new(&body, &body.mass_model().unwrap()).unwrap();
    let mut q = solver.position(&posed(&body, &[])).unwrap();
    let still = vec![0.; solver.model.dof_count()];
    let at = solver.model.qpos_adr(link(&solver, "left.shank")).unwrap();
    let mut place = |degrees: f64| {
        q[at] = degrees.to_radians();
        forward_kinematics(&solver.model, floor(), &q, &still)
    };
    assert!(place(129.).is_ok());
    assert!(place(131.).is_err());
    assert!(place(-1.).is_err());
}

/// Centre of one segment in a posed frame, worked out from the rig alone.
fn centre(body: &Body, frame: &Frame, segment: &Segment) -> Vec3 {
    let i = body.index(&segment.joint).unwrap();
    let [x, y, z, w] = frame.orientation(i).unwrap();
    let [a, b, c] = segment.com_from_joint_m;
    let [p, q, r] = frame.heads()[i];
    Vec3::new(p, q, r) + Quat { w, x, y, z }.rotate(Vec3::new(a, b, c))
}

#[test]
fn a_dropped_person_falls_at_g_without_bending() {
    let body = Body::fit(&parse(MAN).unwrap()).unwrap();
    let solver = Person::new(&body, &body.mass_model_with(&lopsided()).unwrap()).unwrap();
    let frame = body.pose(&Pose::preset("seated").unwrap()).unwrap();
    let still = vec![0.; solver.model.dof_count()];
    let rate = forward_dynamics(
        &solver.model,
        floor(),
        &solver.position(&frame).unwrap(),
        &still,
        &still,
        Vec3::new(0., 0., -GRAVITY_M_S2),
        &vec![Wrench::default(); solver.model.link_count()],
    )
    .unwrap()
    .generalized_acceleration;
    // Metres and radians per second squared. Gravity pulls every part alike.
    for (k, value) in rate.iter().enumerate() {
        let expected = if k == 2 { -GRAVITY_M_S2 } else { 0. };
        assert!((value - expected).abs() < 1e-8, "{k} {value}");
    }
}

/// With the body held, the shank and the foot are one rigid pendulum on the knee. Its closed
/// form is I a = -m g d.
#[test]
fn a_loose_shank_swings_like_a_pendulum() {
    let body = Body::fit(&parse(MAN).unwrap()).unwrap();
    let mass = body.mass_model_with(&lopsided()).unwrap();
    let solver = Person::new(&body, &mass).unwrap();
    let frame = posed(&body, &[("left.hip", 60.), ("left.knee", 20.)]);
    let knee = frame.landmark(&body, "left.knee").unwrap().head_m;
    let (mut inertia, mut torque) = (0., 0.);
    for name in ["left.shank", "left.foot"] {
        let segment = mass.segments.iter().find(|s| s.key() == name).unwrap();
        let c = centre(&body, &frame, segment);
        let (y, z) = (c.y - knee[1], c.z - knee[2]);
        // Both joints turn about +X, so this moment of inertia is the same in every pose.
        inertia += segment.inertia_kg_m2[0][0] + segment.mass_kg * (y * y + z * z);
        torque -= segment.mass_kg * GRAVITY_M_S2 * y;
    }
    let at = solver.model.dof_adr(link(&solver, "left.shank")).unwrap();
    let still = vec![0.; solver.model.dof_count()];
    let hold = |rate: f64| {
        let mut change = still.clone();
        change[at] = rate;
        inverse_dynamics(
            &solver.model,
            floor(),
            &solver.position(&frame).unwrap(),
            &still,
            &change,
            Vec3::new(0., 0., -GRAVITY_M_S2),
            &vec![Wrench::default(); solver.model.link_count()],
        )
        .unwrap()
        .generalized_force[at]
    };
    let swing = torque / inertia;
    assert!(swing.abs() > 5., "{swing} rad/s2");
    // No muscle is needed at that rate, and it is the only such rate.
    assert!(hold(swing).abs() < 1e-9 * torque.abs(), "{}", hold(swing));
    assert!((hold(2. * swing) - torque).abs() < 1e-9 * torque.abs());
}

/// All of the weight goes through one foot. Each joint of that leg then carries the ground's
/// push less the weight below it.
#[test]
fn one_foot_carries_the_body_with_the_moments_worked_out_by_hand() {
    let body = Body::fit(&parse(MAN).unwrap()).unwrap();
    let mass = body.mass_model_with(&lopsided()).unwrap();
    let solver = Person::new(&body, &mass).unwrap();
    let frame = posed(
        &body,
        &[
            ("left.hip", 25.),
            ("left.knee", 40.),
            ("left.ankle", 15.),
            ("spine", 10.),
        ],
    );
    let q = solver.position(&frame).unwrap();
    let still = vec![0.; solver.model.dof_count()];
    let place = forward_kinematics(&solver.model, floor(), &q, &still)
        .unwrap()
        .world_from_link;
    let weight = mass.mass_kg * GRAVITY_M_S2;
    // The solver has its own centre of mass, because it has no collarbones.
    let com = solver.solver_whole(&frame).unwrap().com_m;
    let push = Vec3::new(0., 0., weight);
    let under = Vec3::new(com[0], com[1], 0.);
    let foot = link(&solver, "left.foot");
    let back = place[foot].rotation().inverse();
    let mut ground = vec![Wrench::default(); place.len()];
    ground[foot] = Wrench::new(
        back.rotate((under - place[foot].translation()).cross(push))
            .unwrap(),
        back.rotate(push).unwrap(),
    );
    let force = inverse_dynamics(
        &solver.model,
        floor(),
        &q,
        &still,
        &still,
        Vec3::new(0., 0., -GRAVITY_M_S2),
        &ground,
    )
    .unwrap()
    .generalized_force;
    // Balanced: nothing else has to hold the pelvis up or upright.
    for (k, value) in force[..6].iter().enumerate() {
        assert!(value.abs() < 1e-9 * weight, "{k} {value}");
    }
    for (joint, parts) in [
        ("left.ankle", &["left.foot"][..]),
        ("left.knee", &["left.foot", "left.shank"]),
        ("left.hip", &["left.foot", "left.shank", "left.thigh"]),
    ] {
        let [x, y, z] = frame.landmark(&body, joint).unwrap().head_m;
        let pivot = Vec3::new(x, y, z);
        let mut moment = (under - pivot).cross(push);
        for name in parts {
            let segment = mass.segments.iter().find(|s| s.key() == *name).unwrap();
            let down = Vec3::new(0., 0., -segment.mass_kg * GRAVITY_M_S2);
            moment = moment + (centre(&body, &frame, segment) - pivot).cross(down);
        }
        let name = parts[parts.len() - 1];
        let at = solver.model.dof_adr(link(&solver, name)).unwrap();
        let hinge = solver.kept.iter().find(|c| c.link == name).unwrap();
        let (found, expected) = if hinge.enforced {
            let [a, b, c] = hinge.axis;
            (force[at], -moment.dot(Vec3::new(a, b, c)))
        } else {
            // A ball joint reports three moments in its own axes, so compare their size.
            let [a, b, c] = [force[at], force[at + 1], force[at + 2]];
            (Vec3::new(a, b, c).norm(), moment.norm())
        };
        assert!(expected.abs() > 5., "{joint} {expected}");
        assert!(
            (found - expected).abs() < 1e-9 * weight,
            "{joint} {found} N m for {expected}"
        );
    }
}
