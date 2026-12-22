//! `Body::loads` against FrankenSim's inverse dynamics, on the same people and motions.
use fp_mbd::{Comparison, Person};
use franken_people::{Body, Carry, Clip, Side, parse};

const PEOPLE: [&str; 4] = [
    "28y man 178cm 78kg",
    "26y woman 165cm 60kg",
    "8y boy 128cm 20kg",
    "40y man 178cm 130kg",
];
/// Motion, and the load in the left hand over the mass of the body.
const MOTIONS: [(&str, f64); 4] = [("squat", 0.), ("walk", 0.), ("wave", 0.), ("walk", 0.1)];

fn fit(desc: &str) -> Body {
    Body::fit(&parse(desc).unwrap()).unwrap()
}

fn in_left_hand(mass_kg: f64) -> Vec<Carry> {
    let side = Side::Left;
    let carry = Carry { side, mass_kg };
    (mass_kg > 0.).then_some(carry).into_iter().collect()
}

/// `loads` gets the mass in `carried`, the solver the mass in `held`.
fn run(body: &Body, motion: &str, fps: u32, carried: &[Carry], held: &[Carry]) -> Comparison {
    let mut solver = Person::new(body, &body.mass_model().unwrap()).unwrap();
    solver.carry(held).unwrap();
    let (clip, _) = Clip::named(body, motion, 2.5, fps, None).unwrap();
    solver.compare(&clip, fps, carried).unwrap().1
}

fn worst_force(c: &Comparison) -> f64 {
    c.solver.iter().map(|l| l.force).fold(0., f64::max)
}

#[test]
fn the_solver_finds_the_same_joint_moments() {
    std::thread::scope(|s| {
        for desc in PEOPLE {
            s.spawn(move || {
                let body = fit(desc);
                let mass = body.mass_model().unwrap().mass_kg;
                for (motion, share) in MOTIONS {
                    let carried = in_left_hand(share * mass);
                    let c = run(&body, motion, 24, &carried, &carried);
                    assert_eq!(c.moments.len(), 14, "{desc} {motion}");
                    // A walk has one key per frame, so its accelerations are coarser.
                    let smooth = motion != "walk";
                    let limit = if smooth { 1e-4 } else { 0.01 };
                    for m in &c.moments {
                        assert!(m.gap(m.solver_nm) < limit, "{desc} {motion} {m:?}");
                        // The plain model has no collarbones, one joint for the whole spine
                        // and a forearm that does not twist.
                        let plain = match m.joint.rsplit('.').next().unwrap() {
                            "waist" => 0.11,
                            "shoulder" => 0.06,
                            "neck" => 0.05,
                            "elbow" => 0.03,
                            "wrist" => 0.02,
                            _ => limit,
                        };
                        assert!(m.gap(m.plain_nm) < plain, "{desc} {motion} {m:?}");
                    }
                    for l in c.solver.iter().filter(|_| smooth) {
                        assert!(l.force < 1e-5, "{desc} {motion} {l:?}");
                        assert!(l.shift_m < 1e-5, "{desc} {motion} {l:?}");
                        assert!(l.twist_nm < 1e-3, "{desc} {motion} {l:?}");
                    }
                }
            });
        }
    });
}

#[test]
fn a_finer_walk_closes_the_gap_in_the_ground_force() {
    // Both sides differentiate the frames of a walk in their own way. At 24 fps the ground
    // force therefore differs by 2 to 3 percent of body weight where a foot lands or leaves.
    let body = fit(PEOPLE[0]);
    let [coarse, fine] = [24, 96].map(|fps| worst_force(&run(&body, "walk", fps, &[], &[])));
    assert!(coarse < 0.04, "{coarse}");
    assert!(fine < 0.01 && fine < 0.3 * coarse, "{fine} {coarse}");
}

#[test]
fn a_load_that_the_solver_does_not_hold_is_noticed() {
    let body = fit(PEOPLE[1]);
    let c = run(&body, "wave", 24, &in_left_hand(6.), &[]);
    let gap = |name: &str| {
        let m = c.moments.iter().find(|m| m.joint == name).unwrap();
        m.gap(m.solver_nm)
    };
    assert!(gap("left.elbow") > 0.5 && gap("left.shoulder") > 0.5);
    assert!(gap("right.elbow") < 1e-4);
    assert!(worst_force(&c) > 0.05);
}
