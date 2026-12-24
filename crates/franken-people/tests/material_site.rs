#![forbid(unsafe_code)]
use franken_people::{Body, EXAMPLE_ADULT, Point, Pose, Sample, parse, read_json, site::*};
use std::sync::OnceLock;

fn adult() -> &'static Body {
    static FIT: OnceLock<Body> = OnceLock::new();
    FIT.get_or_init(|| Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap())
}

fn close(p: Point, q: Point) {
    for (x, y) in p.into_iter().zip(q) {
        assert!((x - y).abs() < 1e-10, "{p:?} != {q:?}");
    }
}

fn clip(body: &Body) -> [Sample; 3] {
    [0., 0.3, 1.].map(|time_s| {
        let mut p: Pose = read_json(include_bytes!("finger-curl-start.json")).unwrap();
        p.set("left.index", 10. + 80. * time_s).unwrap();
        Sample {
            time_s,
            frame: body.pose(&p).unwrap(),
        }
    })
}

fn point(vertices: &[Point], site: &MaterialSite) -> Point {
    std::array::from_fn(|k| {
        site.vertices
            .iter()
            .zip(site.barycentric)
            .map(|(&i, w)| vertices[i as usize][k] * w)
            .sum()
    })
}

// Saved failure from a sweep of the left index finger. The closest point
// to its old position at the end of the curl is on the middle finger.
const PAD: usize = 112706;

#[test]
fn the_wire_inverse_validates_the_whole_nail_mapping_before_applying_a_load() {
    let body = adult();
    let samples = clip(body);
    let site = body.material_site(PAD, [1. / 3.; 3], Some(0.0001)).unwrap();
    let map = body.site_map(Target::Person).unwrap();
    let mapping = map.forward(&site).unwrap();
    let record = serde_json::json!({
        "target":"person", "sites":[{"name":"nail",
            "address":{"kind":"inverse","mapping":mapping},
            "loads":[{"sample":1,"load":load()}]
        }]
    });
    let replay = |request: &serde_json::Value| {
        let decoded = read_json(&serde_json::to_vec(request).unwrap())?;
        body.site_report(&decoded, &samples, || Ok(()))
    };
    let report = replay(&record).unwrap();
    let row = &report.sites[0];
    assert!(row.capture.is_none());
    assert_eq!(row.trace.site(), &site);
    assert_eq!(row.loads[0].site, site);
    let address = &record["sites"][0]["address"]["mapping"];
    assert_eq!(address["mesh"], "nails");
    assert_eq!(serde_json::to_value(row.trace.mapping()).unwrap(), *address);
    let mut other = record.clone();
    other["target"] = "four_weights".into();
    assert!(replay(&other).is_err());
    for (key, value) in [
        ("map_sha256", "stale".into()),
        ("mesh", "body".into()),
        ("triangle", 0.into()),
        ("source_triangle", 1.into()),
        (
            "other_owners",
            serde_json::json!([{"mesh":"body","triangle":0,"barycentric":[1.,0.,0.]}]),
        ),
        ("barycentric", serde_json::json!([1., 0., 0.])),
    ] {
        let mut bad = record.clone();
        bad["sites"][0]["address"]["mapping"][key] = value;
        assert!(replay(&bad).is_err(), "{key}");
    }
    let mut absent = record;
    absent["sites"][0]["address"]["mapping"] =
        serde_json::json!({"coverage":"unsupported","target":"person","reason":"missing"});
    assert!(replay(&absent).is_err());
}

#[test]
fn pinch_keeps_opposing_patches_in_the_uncertainty_set() {
    use franken_people::{Pinch, Side};
    let body = adult();
    let base = Pose::preset("stand").unwrap();
    let grip = body.pinch(&base, Side::Left, Pinch::Index).unwrap();
    let frame = body.pose(&grip).unwrap();
    let touching = body.touch(&frame, Side::Left, Pinch::Index).unwrap();
    let collider = body.collider(&frame).unwrap();
    let hit = collider
        .capture_site(touching.contact_m, Some(0.001))
        .unwrap();
    let mut digits = std::collections::BTreeSet::new();
    for f in std::iter::once(hit.site.triangle).chain(hit.alternatives.iter().map(|c| c.triangle)) {
        for i in body.triangles()[f] {
            let primary = usize::from(body.skin()[i as usize].joints[0]);
            let name = &body.joints()[primary].name;
            if let Some((digit, _)) = name.split_once('-') {
                digits.insert(digit);
            }
        }
    }
    assert!(
        digits.contains("finger1") && digits.contains("finger2"),
        "{digits:?}"
    );
}

#[test]
fn closing_the_hand_does_not_move_the_address_to_another_finger() {
    let body = adult();
    let samples = clip(body);
    let first = body.collider(&samples[0].frame).unwrap();
    let pad = body
        .material_site(PAD, [1. / 3.; 3], Some(0.00001))
        .unwrap();
    let at = point(first.vertices(), &pad);
    let acquired = first.capture_site(at, pad.uncertainty_m).unwrap();
    assert_eq!(acquired.site.triangle, PAD);
    assert_eq!(acquired.site.side, PatchSide::Left);
    assert_eq!(first.query(at).unwrap().dominant_joint, "finger2-3.L");
    let last = body.collider(&samples[2].frame).unwrap();
    let wrong = last.query(at).unwrap();
    assert_eq!(wrong.dominant_joint, "finger3-3.L");
    let map = body.site_map(Target::Collider).unwrap();
    let trace = map.trace(&acquired.site, &samples).unwrap();
    let rows = trace.observations();
    assert_eq!(acquired.pose_sha256, rows[0].pose_sha256);
    assert_ne!(rows[0].pose_sha256, rows[2].pose_sha256);
    close(rows[0].source.point_m, at);
    close(rows[2].source.point_m, point(last.vertices(), &pad));
    let difference: f64 = wrong
        .closest_m
        .into_iter()
        .zip(rows[2].source.point_m)
        .map(|(a, b)| (a - b).powi(2))
        .sum();
    assert!(difference.sqrt() > 0.08);
    for sample in rows {
        assert_eq!(sample.error.as_ref().unwrap().distance_m, 0.);
        assert!(sample.source.motion.is_some());
    }
}

#[test]
fn seam_owners_remain_distinct_until_explicit_transfer() {
    let body = adult();
    let site = body.material_site(PAD, [0., 0.75, 0.25], None).unwrap();
    let map = body.site_map(Target::FullWeights).unwrap();
    let other = map.seam_neighbours(&site).unwrap();
    assert_eq!(other.len(), 1);
    assert_ne!(other[0].id, site.id);
    let bind = body.collider(&body.bind_frame()).unwrap();
    let p = point(bind.vertices(), &site);
    close(p, point(bind.vertices(), &other[0]));
    let capture = bind.capture_site(p, None).unwrap();
    let ids: Vec<_> = std::iter::once(capture.site.triangle)
        .chain(capture.alternatives.iter().map(|c| c.triangle))
        .collect();
    assert!(ids.contains(&site.triangle) && ids.contains(&other[0].triangle));
    let nearby = bind.capture_site(p, Some(0.003)).unwrap();
    assert!(nearby.alternatives.len() > capture.alternatives.len());
    let mut binding = Binding::start(body, site.clone(), 0.5).unwrap();
    assert!(binding.change(body, 0.3, Some(nearby.site)).is_err());
    assert_eq!(binding.current(body).unwrap(), &site);
    let event = binding.change(body, 0.6, Some(other[0].clone())).unwrap();
    assert_eq!((event.from, event.to), (site, Some(other[0].clone())));
    let end = binding.change(body, 0.7, None).unwrap();
    assert_eq!(end.from, other[0]);
    assert!(end.to.is_none() && binding.current(body).is_err());
    let vertex = body.material_site(PAD, [1., 0., 0.], None).unwrap();
    assert!(map.seam_neighbours(&vertex).unwrap().len() >= 2);
}

#[test]
fn refuse_stale_or_damaged_state_before_advancing() {
    let body = adult();
    let site = body.material_site(PAD, [0.2, 0.7, 0.1], None).unwrap();
    let bytes = serde_json::to_vec(&site).unwrap();
    let copy: MaterialSite = read_json(&bytes).unwrap();
    assert_eq!(copy, site);
    let mut a = Binding::start(body, site.clone(), 0.).unwrap();
    for id in 0..8 {
        let mut bad = site.clone();
        match id {
            0 => bad.side = PatchSide::Right,
            1 => bad.surface.topology_sha256.clear(),
            2 => bad.vertices.swap(0, 1),
            3 => bad.barycentric.swap(0, 1),
            4 => bad.primitive = 1,
            5 => bad.surface.model.clear(),
            6 => bad.triangle = usize::MAX,
            _ => bad.surface.basis_sha256.clear(),
        }
        assert!(a.change(body, 1., Some(bad)).is_err());
        assert_eq!(a.current(body).unwrap(), &site);
    }
    for weights in [[0.2, 0.5, 0.2], [1., -0.1, 0.1], [0., f64::NAN, 1.]] {
        assert!(body.material_site(PAD, weights, None).is_err());
    }
    let refit = Body::fit(&parse("34y man 180cm 84kg").unwrap()).unwrap();
    assert_eq!(body.vertices().len(), refit.vertices().len());
    assert_eq!(
        refit.validate_site(&site).unwrap_err().code,
        "site_mismatch"
    );
    assert!(a.change(&refit, 1., None).is_err());
    assert_eq!(a.current(body).unwrap(), &site);
    let map = body.site_map(Target::Collider).unwrap();
    assert!(map.trace(&site, &clip(&refit)).is_err());
    let trace = map.trace(&site, &clip(body)).unwrap();
    assert!(trace.transfer_load(&refit, 0, load()).is_err());
}

#[test]
fn exact_maps_round_trip_and_absent_patches_stay_absent() {
    let body = adult();
    let site = body.material_site(PAD, [0.25, 0.5, 0.25], None).unwrap();
    let top = body
        .triangles()
        .iter()
        .position(|t| {
            t.iter()
                .all(|&i| body.vertices()[i as usize][2] > 0.97 * body.person().height_m)
        })
        .unwrap();
    let crown = body.material_site(top, [0., 0., 1.], None).unwrap();
    let samples = clip(body);
    for target in [
        Target::Collider,
        Target::FourWeights,
        Target::FullWeights,
        Target::Person,
    ] {
        let map = body.site_map(target).unwrap();
        let Mapping::Mapped(mut mapped) = map.forward(&site).unwrap() else {
            panic!("missing pad on {target:?}")
        };
        assert_eq!(map.inverse(&mapped).unwrap(), site);
        mapped.barycentric.swap(0, 1);
        assert!(map.inverse(&mapped).is_err());
        let trace = map.trace(&crown, &samples).unwrap();
        for s in trace.observations() {
            assert_eq!(s.projected.is_none(), target == Target::Person);
            assert_eq!(s.error.is_none(), target == Target::Person);
        }
    }
    for target in [Target::Medium, Target::Light, Target::Clothing] {
        let map = body.site_map(target).unwrap();
        assert!(matches!(
            map.forward(&site).unwrap(),
            Mapping::Unsupported { .. }
        ));
    }
}

fn load() -> AppliedLoad {
    AppliedLoad {
        force_n: [4., -2., 7.],
        origin_m: [-0.1, 0., 0.3],
        offset: Some(ProxyOffset {
            local_m: [0., 0., 0.002],
            rate_m_s: [0., 0., 0.0002],
        }),
        query_weight_rates_s_inv: Some([-1., 0.25, 0.75]),
    }
}

#[test]
fn cancel_and_validate_before_returning_a_partial_report() {
    let body = adult();
    let samples = clip(body);
    let site = body
        .material_site(PAD, [0.25, 0.5, 0.25], Some(0.0004))
        .unwrap();
    let request = SiteRequest {
        target: Target::FourWeights,
        sites: vec![RequestSite {
            name: "left index".into(),
            address: Address::Saved {
                site: Box::new(site),
            },
            loads: vec![LoadAt {
                sample: 0,
                load: load(),
            }],
        }],
    };
    let mut visits = 0;
    let stop = body.site_report(&request, &samples, || {
        visits += 1;
        if visits == 5 {
            Err(franken_people::Error::new("cancelled", "stop", "stop"))
        } else {
            Ok(())
        }
    });
    assert_eq!(stop.unwrap_err().code, "cancelled");
    let report = body
        .site_report(&request, &samples[..1], || Ok(()))
        .unwrap();
    assert_eq!(
        (report.coverage[0].mapped, report.coverage[0].requested),
        (1, 1)
    );
    assert!(report.sites[0].loads[0].power.is_none());
    let trace = &report.sites[0].trace;
    let mut bad = load();
    bad.query_weight_rates_s_inv = Some([1.; 3]);
    assert!(trace.transfer_load(body, 0, bad).is_err());
    bad = load();
    bad.force_n[1] = f64::INFINITY;
    assert!(trace.transfer_load(body, 0, bad).is_err());
}
