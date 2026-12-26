use super::*;
use crate::{atlas::Atlas, collider::closest};
use std::collections::BTreeSet;

const PACK: &[u8] = include_bytes!("../../../../assets/anatomy.fpsolid");
const MAN: &str = "26y man 177cm 74kg";
const WOMAN: &str = "26y woman 165cm 60kg";
const BOY: &str = "8y boy 128cm 26kg";
const HEAVY: &str = "40y man 178cm 130kg";
const LEAN: &str = "25y woman 175cm 48kg";

fn fit(who: &str) -> Body {
    Body::fit(&parse(who).unwrap()).unwrap()
}

fn posed(body: &Body, edits: &[(&str, f64)]) -> Frame {
    let mut pose = Pose::default();
    for &(name, angle) in edits {
        for side in ["left", "right"] {
            pose.set(&format!("{side}.{name}"), angle).unwrap();
        }
    }
    body.pose(&pose).unwrap()
}

/// Fitting a body takes seconds, so the bodies run side by side.
fn each<const N: usize>(bodies: [&str; N], check: impl Fn(&str) + Sync) {
    std::thread::scope(|scope| {
        for who in bodies {
            let check = &check;
            scope.spawn(move || check(who));
        }
    });
}

#[test]
fn every_number_has_a_source_and_a_plausible_size() {
    let sources: BTreeSet<_> = SOURCES.iter().map(|s| s.id).collect();
    assert_eq!(sources.len(), SOURCES.len());
    assert!(
        SOURCES
            .iter()
            .all(|s| s.url.starts_with("https://doi.org/"))
    );
    let atlas = Atlas::open(PACK).unwrap();
    let mut names = BTreeSet::new();
    for m in MUSCLES {
        assert!(names.insert(m.id), "{} twice", m.id);
        for side in ["L", "R"] {
            let part = atlas.element(&format!("{}_{side}", m.id)).unwrap();
            assert_eq!(part.layer, "muscle");
        }
        for (value, low, high) in [
            (m.fibre_cm, 3., 45.),
            (m.sarcomere_um, 2., 3.5),
            (m.pennation_deg, 0., 35.),
            (m.area_cm2, 1., 60.),
            (m.volume_cm3, 40., 800.),
        ] {
            let Some(v) = value else { continue };
            assert!(sources.contains(v.source), "{} {}", m.id, v.source);
            assert!((low..high).contains(&v.mean), "{} {}", m.id, v.mean);
        }
    }
}

#[test]
fn lines_start_and_end_on_the_drawn_bones() {
    let atlas = Atlas::open(PACK).unwrap();
    let bones: Vec<_> = atlas
        .select(&["bones"], &[])
        .unwrap()
        .into_iter()
        .filter(|e| !e.id.ends_with("_R"))
        .map(|e| atlas.mesh(&e.id).unwrap())
        .collect();
    let gap = |p: Point| {
        bones
            .iter()
            .flat_map(|m| {
                m.triangles
                    .iter()
                    .map(|t| t.map(|i| m.vertices[i as usize]))
            })
            .map(|t| dist(closest(p, t).0, p))
            .fold(f64::INFINITY, f64::min)
    };
    for m in MUSCLES {
        for end in [m.line.first(), m.line.last()] {
            let Some(Step::At(_, p)) = end else {
                panic!("{} ends off the bones", m.id)
            };
            let off = gap(mul(*p, 0.001));
            assert!(off < 0.0015, "{} ends {off} m from any bone", m.id);
        }
    }
}

/// Virtual work: a muscle's moment arm is how much its line shortens per radian.
#[test]
fn moment_arms_are_the_slope_of_the_line_length() {
    const STEP_DEG: f64 = 0.05;
    each([MAN, WOMAN, BOY, HEAVY, LEAN], |who| {
        let body = fit(who);
        let legs = LegMuscles::new(&body).unwrap();
        let mut compared = 0;
        for (k, joint, angles) in [
            (0, "hip", [0., 30., 60., 90.]),
            (1, "knee", [5., 40., 80., 120.]),
            (2, "ankle", [-30., -10., 0., 15.]),
        ] {
            for angle in angles {
                let [before, at, after] = [-STEP_DEG, 0., STEP_DEG].map(|d| {
                    let frame = posed(&body, &[(joint, angle + d)]);
                    legs.at(&frame).unwrap().muscles
                });
                for ((a, m), b) in before.iter().zip(&at).zip(&after) {
                    let arms = m.moment_arm_m;
                    let given = [arms.hip, arms.knee, arms.ankle][k];
                    let slope = (a.path_m - b.path_m) / (2. * STEP_DEG).to_radians();
                    let arm = given.unwrap_or(0.);
                    assert!(
                        (arm - slope).abs() < (0.01 * slope.abs()).max(2e-5),
                        "{who} {} {joint} {angle}: {arm} against {slope}",
                        m.id
                    );
                    compared += usize::from(given.is_some());
                }
            }
        }
        assert!(compared > 200, "{compared}");
    });
}

/// Sarcomere lengths over the usual movements with a stiff tendon, so that only the scaling
/// of the fibres and the tendon counts. `None` where the fibres leave no room for a tendon.
fn working_range(body: &Body, lines: &[Line]) -> Vec<Option<f64>> {
    let poses: [&[(&str, f64)]; 7] = [
        &[],
        &[("knee", 45.)],
        &[("knee", 90.)],
        &[("hip", 45.), ("knee", 45.)],
        &[("hip", 90.), ("knee", 90.)],
        &[("ankle", 15.)],
        &[("ankle", -25.)],
    ];
    let mut range = Vec::new();
    for edits in poses {
        let frame = posed(body, edits);
        for line in lines {
            range.push(line.size.as_ref().map(|size| {
                let fibres = line.length_m(body, &frame) - size.slack_m;
                OPTIMUM_UM * fibres / size.fibre_m
            }));
        }
    }
    range
}

#[test]
fn scaling_to_a_body_keeps_the_working_range_of_the_fibres() {
    let specimen = fit(SPECIMEN);
    let reference = working_range(&specimen, &LegMuscles::new(&specimen).unwrap().lines);
    const MEASURED: usize = 7 * 2 * 24;
    assert_eq!(reference.iter().flatten().count(), MEASURED);
    let shift = |body: &Body, lines: &[Line]| {
        let shifts: Vec<_> = working_range(body, lines)
            .into_iter()
            .zip(&reference)
            .filter_map(|(a, b)| Some((a? - (*b)?).abs()))
            .collect();
        (shifts.len(), shifts.into_iter().fold(0., f64::max))
    };
    each([MAN, WOMAN, HEAVY, LEAN, BOY], |who| {
        let body = fit(who);
        let (compared, worst) = shift(&body, &LegMuscles::new(&body).unwrap().lines);
        assert_eq!(compared, MEASURED, "{who}");
        assert!(worst < 0.35, "{who} {worst} µm");
    });
    // The fibres of an adult in the leg of a child must fail the same test. Some do not even
    // leave room for a tendon.
    let boy = fit(BOY);
    let mut lines = trace_lines(&boy);
    let fixed = fixed_limbs(&boy).unwrap();
    for line in &mut lines {
        line.measure(&boy, line.length_m(&boy, &fixed), 1.);
    }
    let (compared, worst) = shift(&boy, &lines);
    assert!(compared < MEASURED && worst > 0.7, "{compared} {worst} µm");
}

#[test]
fn missing_measurements_leave_the_force_out() {
    let body = fit(WOMAN);
    let legs = LegMuscles::new(&body).unwrap();
    let report = legs.at(&posed(&body, &[])).unwrap();
    assert_eq!(report.muscles.len(), 2 * MUSCLES.len());
    let bare: BTreeSet<_> = report
        .muscles
        .iter()
        .filter(|m| m.capacity.is_none())
        .map(|m| (m.id, m.missing.len()))
        .collect();
    let expected = [("POPLITEUS", 4), ("TENSOR_FASCIAE_LATAE", 2)];
    assert_eq!(bare, BTreeSet::from(expected));
    assert!(
        report
            .muscles
            .iter()
            .all(|m| m.capacity.is_none() || m.missing.is_empty())
    );
}

#[test]
fn both_legs_of_a_level_pose_agree() {
    let body = fit(MAN);
    let legs = LegMuscles::new(&body).unwrap();
    let frame = posed(&body, &[("hip", 40.), ("knee", 70.)]);
    let report = legs.at(&frame).unwrap();
    let (left, right) = report.muscles.split_at(MUSCLES.len());
    for (l, r) in left.iter().zip(right) {
        assert_eq!((l.id, l.side, r.side), (r.id, Side::Left, Side::Right));
        assert!((l.path_m - r.path_m).abs() < 1e-4, "{}", l.id);
    }
    let error = legs.at(&fit(WOMAN).bind_frame()).unwrap_err();
    assert_eq!(error.code, "frame_mismatch");
}

#[test]
fn muscle_and_tendon_pull_alike() {
    let size = Size {
        fibre_m: 0.05,
        depth_m: 0.02,
        slack_m: 0.3,
        area_m2: 0.004,
        area_source: "test",
    };
    let along = (0.05_f64.powi(2) - 0.02_f64.powi(2)).sqrt();
    // At its best length the muscle pulls with all its force and stretches the tendon by 3.3%.
    let best = size.capacity(0.3 * (1. + TENDON_STRAIN) + along);
    assert_eq!(best.reach, Reach::Pulls);
    assert!((best.force_n - TENSION_PA * 0.004).abs() < 1.);
    assert!((best.tendon_strain - TENDON_STRAIN).abs() < 1e-6);
    assert!((best.sarcomere_um.unwrap() - OPTIMUM_UM).abs() < 1e-4);
    // Hanging slack, or pulled past any overlap, it holds nothing and says which.
    for (path, reach) in [(0.29, Reach::TooShort), (0.40, Reach::TooLong)] {
        let idle = size.capacity(path);
        assert_eq!((idle.reach, idle.force_n), (reach, 0.));
    }
    assert!(FORCE_LENGTH.windows(2).all(|w| w[0][0] < w[1][0]));
    assert!(force_share(1.2) == 0. && force_share(5.) == 0.);
    assert!((force_share(2.7) - 1.).abs() < 1e-12);
    let slope = (force_share(2.) - force_share(1.9)) / 0.1;
    assert!((slope - 0.42).abs() < 1e-3);
}
