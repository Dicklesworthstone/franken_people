use super::*;

fn person(text: &str) -> Person {
    crate::parse(text).unwrap().resolve().unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9 * (1. + b.abs())
}

/// Every printed cell comes back for a person of the size and age of the people tested.
#[test]
fn elbows_reproduce_the_printed_table() {
    for (sex, text) in ["24y man 180.1cm 81.5kg", "23y woman 166.1cm 67.3kg"]
        .into_iter()
        .enumerate()
    {
        let who = person(text);
        for (action, grid) in [
            (ElbowFlexion, &ELBOW_FLEXION[sex]),
            (ElbowExtension, &ELBOW_EXTENSION[sex]),
        ] {
            for (speed, row) in ELBOW_SPEEDS.into_iter().zip(grid) {
                for (angle, cell) in ELBOW_DEG.into_iter().zip(row) {
                    let got = torque(&who, action, angle, speed).unwrap();
                    let few = got.assumes == [FewMoveThisFast];
                    assert_eq!(few, cell.is_none(), "{got:?}");
                    let [mean, sd] = cell.unwrap_or_default();
                    assert!(
                        close(got.torque_nm, mean) && close(got.sd_nm, sd),
                        "{got:?}"
                    );
                }
            }
        }
    }
}

/// The formula has its best angle at C3, and keeps 75% and 50% there at the speeds C4 and C5.
#[test]
fn legs_follow_the_formula_of_the_paper() {
    for g in &LEGS {
        for c in &g.curves {
            let [_, best, slow, fast, growth] = c.shape;
            let at = |v: f64| c.at(best.to_degrees(), v.to_degrees())[0] / c.size;
            assert!(close(at(0.), 1.));
            assert!(close(at(slow), 0.75) && close(at(fast), 0.5));
            assert!(close(at(-slow), 0.75 * (1. + growth * slow)));
        }
    }
    // Knee extension of a man of the youngest group, worked out by hand from the paper.
    let who = person("19.6y man 174.8cm 72.8kg");
    let got = torque(&who, KneeExtension, 60., 0.).unwrap();
    let by_hand =
        0.163 * 72.8 * 9.80665 * 1.748 * (1.258_f64 * (std::f64::consts::FRAC_PI_3 - 1.133)).cos();
    assert!((got.torque_nm - by_hand).abs() < 1e-6, "{got:?}");
    assert!(
        got.assumes.is_empty() && (got.torque_nm - 202.2).abs() < 0.2,
        "{got:?}"
    );
}

#[test]
fn children_match_their_age_and_say_when_a_curve_is_borrowed() {
    let who = person("8.5y girl 130cm 28kg");
    let still = torque(&who, KneeExtension, 90., 0.).unwrap();
    // The interval printed for girls of 8 is 1.44 to 1.91 N m/kg.
    assert!((still.torque_nm / 28. - 1.675).abs() < 1e-9 && still.assumes.is_empty());
    let moving = torque(&who, KneeExtension, 60., 120.).unwrap();
    assert_eq!(moving.assumes, [CurveOfYoungAdults]);
    assert!(moving.torque_nm > 0.4 * still.torque_nm && moving.torque_nm < still.torque_nm);
    let fast = torque(&who, ElbowExtension, 110., 300.).unwrap();
    assert_eq!(fast.torque_nm, 0.);
    assert_eq!(fast.assumes, [CurveOfYoungAdults, FewMoveThisFast]);
    let other = torque(&who, HipAbduction, 20., 0.).unwrap();
    assert_eq!(other.assumes, [OnePosture]);
    let moving = torque(&who, HipAbduction, 0., 60.).unwrap();
    assert_eq!(moving.assumes, [BeyondTestedSpeeds]);
    // Adults were tested up to 74 degrees at the hip, these children at 90.
    let hip = torque(&who, HipExtension, 45., 0.).unwrap();
    assert_eq!(hip.assumes, [BeyondTestedAngles, CurveOfYoungAdults]);
}

#[test]
fn untested_people_are_refused() {
    for (text, action) in [
        ("3y boy 95cm 14kg", KneeExtension),
        ("80y woman 160cm 60kg", KneeExtension),
        ("50y man 178cm 80kg", ElbowFlexion),
        ("30y man 178cm 80kg", HipAbduction),
        ("10y girl 139cm 33kg", AnklePlantarflexion),
        ("60y man 178cm 80kg", TrunkExtension),
    ] {
        let e = torque(&person(text), action, 0., 0.).unwrap_err();
        assert_eq!(e.code, "outside_model", "{text} {action:?}");
        assert!(e.hint.contains(" to "), "{}", e.hint);
    }
    let who = person("30y man 178cm 80kg");
    assert!(torque(&who, KneeExtension, f64::NAN, 0.).is_err());
}

/// Above 150 degrees per second the knee follows the formula, and says so.
#[test]
fn fast_legs_go_on_along_the_curve() {
    let who = person("24y man 178cm 75kg");
    let at = |speed: f64| torque(&who, KneeExtension, 60., speed).unwrap();
    assert!(at(150.).assumes.is_empty() && at(-75.).assumes.is_empty());
    assert_eq!(at(300.).assumes, [BeyondTestedSpeeds]);
    assert!(at(300.).torque_nm < 0.8 * at(150.).torque_nm);
    // Nobody measured faster stretching, so the torque stops growing there.
    assert_eq!(at(-200.).assumes, [BeyondTestedSpeeds]);
    assert!(close(at(-200.).torque_nm, at(-75.).torque_nm));
}

#[test]
fn a_wrist_at_rest_is_a_guess_between_two_speeds() {
    let who = person("25y man 176cm 74.3kg");
    let at = |speed: f64| torque(&who, WristFlexion, 10., speed).unwrap();
    assert_eq!(at(0.).assumes, [PeakOfTheMovement, BetweenTestedSpeeds]);
    assert_eq!(at(90.).assumes, [PeakOfTheMovement]);
    assert!(close(
        2. * at(0.).torque_nm,
        at(90.).torque_nm + at(-90.).torque_nm
    ));
}

/// Without a jump that a simulated joint would feel, and never pushing the wrong way.
#[test]
fn torque_changes_smoothly_and_never_turns_around() {
    for text in [
        "12y boy 150cm 42kg",
        "24y woman 165cm 60kg",
        "40y man 178cm 80kg",
        "70y man 174cm 80kg",
    ] {
        let who = person(text);
        for action in Action::ALL {
            for speed in (-120..=480).step_by(40).map(f64::from) {
                let Ok(mut last) = torque(&who, action, -40., speed) else {
                    continue;
                };
                for angle in -39..130 {
                    let now = torque(&who, action, f64::from(angle), speed).unwrap();
                    assert!(now.torque_nm >= 0. && now.torque_nm.is_finite(), "{now:?}");
                    let few = now.assumes.contains(&FewMoveThisFast)
                        || last.assumes.contains(&FewMoveThisFast);
                    let step = (now.torque_nm - last.torque_nm).abs();
                    assert!(few || step < 6., "{step} {last:?} {now:?}");
                    last = now;
                }
            }
        }
    }
}

#[test]
fn shortening_weakens_and_ages_join() {
    let man = person("22y man 178cm 75kg");
    for action in Action::ALL {
        let Ok(still) = torque(&man, action, 45., 0.) else {
            continue;
        };
        let mut last = still.torque_nm;
        for speed in [30., 60., 120., 240.] {
            let now = torque(&man, action, 45., speed).unwrap().torque_nm;
            assert!(now <= last + 1e-9, "{action:?} at {speed}");
            last = now;
        }
    }
    let at = |age: f64| {
        let who = person(&format!("{age}y man 178cm 75kg"));
        torque(&who, KneeExtension, 60., 0.).unwrap()
    };
    for age in 18..75 {
        let (a, b) = (at(f64::from(age)), at(f64::from(age + 1)));
        assert!(
            (a.torque_nm - b.torque_nm).abs() < 0.03 * a.torque_nm,
            "{age}"
        );
        assert_eq!(
            a.assumes.contains(&BetweenAgeGroups),
            (26..55).contains(&age)
        );
    }
}

#[test]
fn every_test_names_a_listed_source() {
    for action in Action::ALL {
        assert_eq!(Action::named(&action.name()).unwrap(), action);
        for t in action.tested() {
            assert!(SOURCES.iter().any(|s| s.id == t.source), "{}", t.source);
        }
    }
    assert_eq!(Action::named("shrug").unwrap_err().code, "unknown_action");
}
