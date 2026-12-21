#![forbid(unsafe_code)]
use franken_people::*;
#[test]
fn profiles() {
    let mut head_sizes = Vec::new();
    for desc in [
        EXAMPLE_ADULT,
        EXAMPLE_CHILD,
        "26y woman 165cm 60kg",
        "8y boy 1.28m 26kg",
    ] {
        let body = Body::fit(&parse(desc).unwrap()).unwrap();
        let r = body.report();
        println!("{desc} {}", serde_json::to_string(r).unwrap());
        assert!(r.height_error_m.abs() < 1e-11 && r.mass_error_kg.abs() < 1e-7);
        assert!(body.vertices().iter().flatten().all(|v| v.is_finite()));
        let leg = body.joint("upperleg01.L").unwrap();
        assert!(leg.head_m[0] > 0. && leg.head_m[2] > body.joint("foot.L").unwrap().head_m[2]);
        let head = body.joint("head").unwrap();
        head_sizes.push((head.tail_m[2] - head.head_m[2]) / r.height_m);
        assert!(body.joint("a_knee").is_err());
    }
    assert!(head_sizes[1] > head_sizes[0]);
}
#[test]
fn proportions() {
    let mut a = parse(EXAMPLE_ADULT).unwrap();
    let mut ratio = 0.;
    for legs in [Legs::Short, Legs::Average, Legs::Long] {
        a.legs = legs;
        let b = Body::fit(&a).unwrap();
        assert!(b.report().leg_fraction > ratio);
        ratio = b.report().leg_fraction;
    }
    let baseline = Body::fit(&a).unwrap();
    a.body_fat_percent = Some(25.);
    let other = Body::fit(&a).unwrap();
    assert_ne!(baseline.vertices(), other.vertices());
    assert!(baseline.report().muscle_control > other.report().muscle_control);
    a.mass_kg = 330.;
    assert!(matches!(Body::fit(&a),Err(Error{code,..}) if code=="infeasible"));
}

#[test]
fn body_and_rig_change_continuously_across_age_knots() {
    let mut r = parse("17y girl 1.67m 62kg 24% fat").unwrap();
    for age in [7., 12., 16., 18., 19., 21., 42., 86.] {
        let mut sample = |offset| {
            r.age_years = age + offset;
            Body::fit(&r).unwrap()
        };
        let (a, b) = (sample(-0.00001), sample(0.00001));
        let points = |body: &Body| {
            body.joints()
                .iter()
                .flat_map(|j| [j.head_m, j.tail_m])
                .collect::<Vec<_>>()
        };
        for (x, y) in a
            .vertices()
            .iter()
            .copied()
            .chain(points(&a))
            .zip(b.vertices().iter().copied().chain(points(&b)))
        {
            for (u, v) in x.into_iter().zip(y) {
                assert!((u - v).abs() < 1e-6, "discontinuity at {age} ({u} vs {v})");
            }
        }
    }
}
