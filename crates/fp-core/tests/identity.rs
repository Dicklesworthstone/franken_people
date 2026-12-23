//! These are typed requests, before any host has normalized the age or sign.
#![forbid(unsafe_code)]
use fp_core::{EXAMPLE_ADULT, EXAMPLE_CHILD, HeightSource, Request, parse};

fn replay(r: &Request) {
    let p = r.resolve().unwrap();
    let q = p.request.resolve().unwrap();
    assert_eq!(p, q);
    let text = serde_json::to_vec(&q.request).unwrap();
    let restored: Request = serde_json::from_slice(&text).unwrap();
    assert_eq!(p, restored.resolve().unwrap());
    assert_eq!(p, restored.resolve_stored(&p.id).unwrap());
}

#[test]
fn infer_from_the_normalized_age_only_inside_the_reference() {
    let mut r = parse(EXAMPLE_CHILD).unwrap();
    r.mass_kg = 14.;
    r.age_years = 2.00000000046;
    let p = r.resolve().unwrap();
    assert_eq!(p.request.age_years, 2.0000000005);
    assert_eq!(p.height_m, 0.8571530001);
    assert_eq!(p.height_source, HeightSource::WhoMedian24To60Months);
    assert_eq!(
        p.id,
        "fp1_b3e858a0d8f536cea843b2219a9e0fd33b37f851b1224e44b15309d14cf64a75"
    );
    for age in [2., 2.00000000005, 2.00000000046, 3.5, 4.99999999999, 5.] {
        r.age_years = age;
        replay(&r);
        let inferred = r.resolve().unwrap();
        let mut explicit = r.clone();
        explicit.height_m = Some(inferred.height_m);
        let explicit = explicit.resolve().unwrap();
        assert_eq!(explicit.height_m, inferred.height_m);
        assert_eq!(explicit.height_source, HeightSource::Supplied);
        assert_ne!(explicit.id, inferred.id);
    }
    for age in [2_f64.next_down(), 5_f64.next_up(), 5.00000000001] {
        r.age_years = age;
        assert!(r.resolve().is_err(), "{age}");
    }
    r.age_years = 5.00000000001;
    r.height_m = Some(1.1);
    replay(&r);
    r.age_years = 110.;
    replay(&r);
    r.age_years = 110_f64.next_up();
    assert!(r.resolve().is_err());
}

#[test]
fn signed_zeros_converge_but_nonzero_controls_are_not_rounded() {
    let r = parse("32y man 178cm 74kg").unwrap();
    let p = r.resolve().unwrap();
    assert_eq!(
        p.id,
        "fp1_3d394917646f55a0f9e28aafab33241d03fb3921b938ff177cf491dabdb07f5a"
    );
    let original = serde_json::to_value(&r).unwrap();
    let keys = original["build"].as_object().unwrap().keys();
    assert_eq!(keys.len(), 9);
    for key in keys {
        let mut value = original.clone();
        for v in [-0., 1e-13, -1e-13] {
            value["build"][key] = v.into();
            let edited: Request = serde_json::from_value(value.clone()).unwrap();
            replay(&edited);
            let changed = edited.resolve().unwrap();
            assert_eq!(p.id == changed.id, v == 0., "{key} {v}");
            if v == 0. {
                assert_eq!(
                    serde_json::to_string(&changed.request).unwrap(),
                    serde_json::to_string(&r).unwrap()
                );
            }
        }
    }
    let mut legacy = r.clone();
    legacy.build.arms = -0.;
    let key = "fp1_77631057c4158a5a0418ba73285896df0d859851be8ddb5a4bd169ad4e5134ae";
    assert_eq!(legacy.resolve_stored(key).unwrap(), p);
    assert!(r.resolve_stored(key).is_err());
    legacy.mass_kg += 1.;
    assert!(legacy.resolve_stored(key).is_err());
    replay(&parse(EXAMPLE_ADULT).unwrap());
    replay(&parse(EXAMPLE_CHILD).unwrap());
}
