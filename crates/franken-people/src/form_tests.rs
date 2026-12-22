//! Cross-checks for the two section fields, the mass solve and the rig.
use crate::{
    Body, Build, JOINTS, Legs, Pose, Request, Sex,
    basis::Basis,
    math::{dist, mix},
};
use std::f64::consts::TAU;

fn request(sex: Sex, height_m: f64, mass_kg: f64) -> Request {
    Request {
        sex,
        age_years: 28.,
        height_m: Some(height_m),
        mass_kg,
        legs: Legs::Average,
        body_fat_percent: None,
        muscularity: None,
        build: Build::default(),
        face: 0,
    }
}

fn fit(r: &Request) -> Body {
    let b = Body::fit(r).unwrap();
    assert!((b.report().height_m - r.height_m.unwrap()).abs() < 1e-10);
    assert!((b.report().mass_proxy_kg - r.mass_kg).abs() < 1e-6);
    b
}

#[test]
fn raised_shoulders_and_gluteal_relief_preserve_fitted_volume() {
    for mass in [89., 107., 122.] {
        fit(&Request {
            age_years: 29.,
            body_fat_percent: Some(9.),
            muscularity: Some(1.),
            ..request(Sex::Male, 1.88, mass)
        });
    }
}

#[test]
fn developed_build_grows_the_limbs_at_fixed_mass() {
    for height in [1.65_f64, 1.88, 2.0] {
        let mass = 107. * (height / 1.88).powi(3);
        let tapes = |control| {
            fit(&Request {
                age_years: 29.,
                body_fat_percent: Some(9.),
                muscularity: Some(control),
                ..request(Sex::Male, height, mass)
            })
            .measure(false)
            .unwrap()
            .values
        };
        let middle = tapes(0.5);
        let developed = tapes(1.);
        for key in [
            "chest_m",
            "waist_m",
            "left.upper_arm_m",
            "right.upper_arm_m",
            "left.thigh_m",
            "right.thigh_m",
            "left.calf_m",
            "right.calf_m",
        ] {
            let change = developed[key].unwrap() - middle[key].unwrap();
            let expected = if key == "waist_m" { -change } else { change };
            assert!(expected > 0., "height {height}, {key} changed by {change}");
        }
    }
}

#[test]
fn continuous_on_angular_seam_and_at_stations() {
    let basis = Basis::get().unwrap();
    for form in &basis.forms {
        for field in [&form.torso, &form.leg, &form.arm] {
            for (i, row) in field.stations.iter().enumerate() {
                let z = field.start + i as f64 * field.step;
                let [x, y, _] = row.origin;
                // Approach the zero-angle knot from both directions.
                let sample = |angle: f64, dz: f64| {
                    field
                        .sample([x + 10. * angle.cos(), y + 10. * angle.sin(), z + dz])
                        .1
                };
                let knot = sample(0., 0.);
                assert!(dist(knot, row.ring[0]) < 1e-9);
                assert!(dist(sample(-1e-8, 0.), sample(1e-8, 0.)) < 1e-4);
                assert!(dist(sample(0., -1e-7), sample(0., 1e-7)) < 1e-4);
                for k in 0..64 {
                    let [reference, target, band] = sample(k as f64 * TAU / 64., 0.);
                    assert!(reference > 0. && target > 0. && band >= -1e-9);
                }
            }
        }
    }
}

#[test]
fn facial_growth_preserves_stature_on_the_mesh() {
    for (age_years, height, mass) in [(3.5, 0.99, 17.), (8., 1.28, 26.), (15., 1.63, 54.)] {
        for sex in [Sex::Female, Sex::Male] {
            let body = fit(&Request {
                age_years,
                ..request(sex, height, mass)
            });
            let crown = body
                .vertices()
                .iter()
                .map(|p| p[2])
                .fold(f64::MIN, f64::max);
            let sole = body
                .vertices()
                .iter()
                .map(|p| p[2])
                .fold(f64::MAX, f64::min);
            assert!((crown - sole - height).abs() < 1e-10);
        }
    }
}

#[test]
fn adult_controls_fade_in_continuously() {
    for sex in [Sex::Male, Sex::Female] {
        let at = |age| {
            fit(&Request {
                age_years: age,
                ..request(sex, 1.71, 64.)
            })
        };
        let low = at(18.);
        let middle = at(19.5);
        let high = at(21.);
        assert_eq!(low.report().adult_form, None);
        assert_eq!(low.report().adult_form_weight, 0.);
        assert_eq!(middle.report().adult_form, Some(sex));
        assert_eq!(middle.report().adult_form_weight, 0.5);
        assert_eq!(high.report().adult_form_weight, 1.);
        assert!(std::ptr::eq(low.skin(), low.basis.influences.as_slice()));
        for (body, age) in [(&low, 18.0001), (&high, 20.9999)] {
            let near = at(age);
            for (&a, &b) in body.vertices().iter().zip(near.vertices()) {
                assert!(dist(a, b) < 1e-6);
            }
            for (a, b) in body.joints().iter().zip(near.joints()) {
                assert!(dist(a.head_m, b.head_m) < 1e-6);
            }
        }
    }
}

#[test]
fn distinct_families_and_local_controls_at_fixed_volume() {
    let r = request(Sex::Female, 1.71, 66.);
    let female = fit(&r);
    let male = fit(&Request {
        sex: Sex::Male,
        ..r.clone()
    });
    assert_eq!(male.triangles(), female.triangles());
    // Geometrically different rings after normalization rule out one
    // surface with only a whole-body scale or a translation.
    let aspect = |b: &Body| {
        let ring = &b.basis.waist;
        let span = |j: usize| {
            let v = ring.iter().map(|&i| b.vertices()[i][j]);
            v.clone().fold(f64::NEG_INFINITY, f64::max) - v.fold(f64::INFINITY, f64::min)
        };
        span(0) / span(1)
    };
    assert!((aspect(&female) - aspect(&male)).abs() > 0.02);
    let edit = fit(&Request {
        legs: Legs::Long,
        build: Build {
            waist: 0.6,
            shoulders: -0.25,
            ..Build::default()
        },
        ..r
    });
    assert!(edit.report().waist_loop_m > female.report().waist_loop_m);
    assert!(edit.report().leg_length_m > female.report().leg_length_m);
}

#[test]
fn extreme_adults_keep_normalized_weights_and_the_affine_fit() {
    for (sex, height, mass, fat) in [(Sex::Male, 1.6, 100., 38.), (Sex::Female, 1.8796, 55., 18.)] {
        let b = fit(&Request {
            body_fat_percent: Some(fat),
            ..request(sex, height, mass)
        });
        let rest = b.skin_frame(&b.bind_frame()).unwrap();
        for (i, w) in b.skin().iter().enumerate() {
            assert!(w.weights.iter().all(|&a| a.is_finite() && a >= 0.));
            assert!(w.weights.windows(2).all(|a| a[0] >= a[1]));
            assert!((w.weights.iter().sum::<f64>() - 1.).abs() < 1e-12);
            for (k, (&id, &weight)) in w.joints.iter().zip(&w.weights).enumerate() {
                assert!(usize::from(id) < JOINTS);
                if weight == 0. {
                    assert_eq!(id, 0);
                } else {
                    assert!(!w.joints[..k].contains(&id));
                }
            }
            assert!(dist(rest[i], b.vertices()[i]) < 1e-11);
        }
        for (i, &p) in b.basis.points.iter().enumerate().step_by(23) {
            let sample = |s| {
                let mut shape = b.shape;
                shape.transverse = s;
                shape.map(b.basis.regions[i], p)
            };
            assert!(dist(sample(1.12), mix(sample(0.69), sample(1.55), 0.5)) < 1e-12);
        }
        for pose in ["stand", "seated", "reach", "squat"] {
            let frame = b.pose(&Pose::preset(pose).unwrap()).unwrap();
            let vertices = b.skin_frame(&frame).unwrap();
            assert!(vertices.iter().flatten().all(|x| x.is_finite()));
        }
    }
}
