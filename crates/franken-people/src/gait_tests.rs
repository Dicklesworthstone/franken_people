use super::*;
use crate::{EXAMPLE_ADULT, Pose, parse};

fn comfortable() -> (Level, f64, Curves) {
    let level = level().unwrap();
    let group = level.speeds["comfortable"].clone();
    (level, group.froude, group.mean)
}

#[test]
fn the_measured_mean_agrees_with_itself_everywhere() {
    let (level, froude, mean) = comfortable();
    let r = compare(&level, froude, &mean, None).unwrap();
    assert_eq!((r.agree, r.compared), (14, 14));
    assert!(r.missing.is_empty(), "{:?}", r.missing);
    for c in &r.curves {
        assert!(
            c.inside_percent == 100. && c.off_by < 1e-9,
            "{} {}",
            c.curve,
            c.off_by
        );
    }
}

#[test]
fn a_shift_of_a_tenth_of_the_cycle_fails() {
    let (level, froude, mean) = comfortable();
    for by in [5, 45] {
        let mut late = mean.clone();
        for c in late.values_mut() {
            c.pop();
            c.rotate_right(by);
            c.push(c[0]);
        }
        let r = compare(&level, froude, &late, None).unwrap();
        // People differ so much in the turn of the pelvis and in hip adduction that these two
        // cannot show it.
        let still: Vec<_> = (r.curves.iter().filter(|c| c.agrees))
            .map(|c| c.curve.as_str())
            .collect();
        assert_eq!(still, ["hip_adduction", "pelvis_turn"]);
    }
}

#[test]
fn a_missing_or_broken_curve_is_named_and_never_agrees() {
    let (level, froude, mut walk) = comfortable();
    walk.remove("knee");
    walk.get_mut("thigh").unwrap()[7] = f64::NAN;
    walk.get_mut("foot").unwrap().pop();
    let extra = walk["ankle"].clone();
    walk.insert("elbow".into(), extra);
    let r = compare(&level, froude, &walk, None).unwrap();
    assert_eq!(r.missing, ["elbow", "foot", "knee", "thigh"]);
    assert_eq!((r.agree, r.compared), (11, 11));
}

#[test]
fn speeds_nobody_walked_are_refused_and_others_lie_between() {
    let (level, froude, _) = comfortable();
    for f in [0.03, 0.4] {
        assert_eq!(target(&level, f).unwrap_err().code, "outside_model");
    }
    let (slow, fast) = (&level.speeds["slow"], &level.speeds["fast"]);
    let peak = |c: &Curves| c["ankle_moment"].iter().copied().fold(0., f64::max);
    let between = peak(&target(&level, 0.5 * (slow.froude + froude)).unwrap().0);
    assert!(peak(&slow.mean) < between && between < peak(&fast.mean));
}

#[test]
fn both_legs_of_the_measured_people_carry_their_weight() {
    // Averaged over a cycle, each leg carries half the weight.
    for g in level().unwrap().speeds.values() {
        let mean = |k: &str| g.mean[k][..50].iter().sum::<f64>() / 25.;
        assert!((mean("force_up") / GRAVITY_M_S2 - 1.).abs() < 0.015);
        assert!(mean("force_forward").abs() < 0.02);
        // Thigh, knee, ankle and foot are four readings of one chain.
        let [foot, thigh, knee, ankle] =
            ["foot", "thigh", "knee", "ankle"].map(|k| &g.mean[k][..50]);
        let chain = foot.iter().zip(thigh).zip(knee).zip(ankle);
        for (i, (((foot, thigh), knee), ankle)) in chain.enumerate() {
            let closed = foot - (thigh - knee);
            assert!((closed - ankle).abs() < 6., "{i} {closed}");
        }
    }
}

#[test]
fn signs_and_sides_follow_the_reference() {
    let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
    let read = |edits: &[&str], side: Side| -> BTreeMap<&'static str, f64> {
        let mut p = Pose::preset("stand").unwrap();
        for e in edits {
            p.edit(e).unwrap();
        }
        angles(&b.pose(&p).unwrap(), side).into_iter().collect()
    };
    for (side, name) in [(Side::Left, "left"), (Side::Right, "right")] {
        let still = read(&[], side);
        let moved = |edit: &str, k: &str| read(&[&format!("{name}.{edit}")], side)[k] - still[k];
        assert!((moved("hip=30", "thigh") - 30.).abs() < 1.5);
        assert!((moved("knee=40", "knee") - 40.).abs() < 1.5);
        assert!((moved("ankle=10", "ankle") - 10.).abs() < 1.5);
    }
    // One frame by hand, for a body of 1 kg: the ground pushes with 10 N, 10 cm in front of the
    // joint. The calf holds 1 N m. At the knee the flexors hold it, at the hip the extensors.
    let up: Point = [0., 0., 10.];
    let lever: Point = [0., -0.1, -0.9];
    let hold = mul(cross(lever, up), -1.);
    let k: BTreeMap<_, _> = kinetics(&[hold; 6], up, Side::Left, 1.)
        .into_iter()
        .collect();
    assert!((k["ankle_moment"] - 1.).abs() < 1e-12 && (k["knee_moment"] + 1.).abs() < 1e-12);
    assert!((k["hip_moment"] - 1.).abs() < 1e-12 && k["force_up"] == 10.);
    // The foot stands 5 cm further in than the hip, so the abductors hold the pelvis.
    for (side, x) in [(Side::Left, -0.05), (Side::Right, 0.05)] {
        let hold = mul(cross([x, 0., -0.9], up), -1.);
        let k: BTreeMap<_, _> = kinetics(&[hold; 6], up, side, 1.).into_iter().collect();
        assert!((k["hip_side_moment"] - 0.5).abs() < 1e-12, "{side:?} {k:?}");
    }
}

#[test]
fn a_walk_gets_a_score_for_every_curve() {
    let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
    let (short, gait) = Clip::walk(&b, None, 1., 100).unwrap();
    let refused = b.against_gait(&short, &gait, || Ok(())).unwrap_err();
    assert_eq!(refused.code, "invalid_clip");
    // 3 s at 80 frames a second stays inside the 256 keys of one clip.
    let (clip, gait) = Clip::walk(&b, None, 3., 80).unwrap();
    let r = b.against_gait(&clip, &gait, || Ok(())).unwrap();
    assert_eq!((r.compared, r.missing.len()), (14, 0));
    let up = r.curves.iter().find(|c| c.curve == "force_up").unwrap();
    let mean = up.walk[..50].iter().sum::<f64>() / 25. / GRAVITY_M_S2;
    assert!((mean - 1.).abs() < 0.05, "{mean}");
    assert_eq!(r.steps.len(), 2);
    let stretched = Gait {
        step_length_m: 1.4 * gait.step_length_m,
        ..gait
    };
    let long = steps(&level().unwrap(), &stretched, b.report().height_m).unwrap();
    assert!(
        r.steps[0].agrees && !long[0].agrees,
        "{:?} {long:?}",
        r.steps
    );
    // Masses change loads and leave angles alone.
    assert!(up.off_by_with_published_masses.is_some());
    let knee = r.curves.iter().find(|c| c.curve == "knee").unwrap();
    assert!(knee.off_by_with_published_masses.is_none());
}
