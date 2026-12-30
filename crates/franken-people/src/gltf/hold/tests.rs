use super::*;
use crate::{
    Clip, EXAMPLE_ADULT,
    gltf::{animation, joint_nodes},
    parse,
};

fn arc(theta: f64) -> Rig {
    let rest = [0., 0., 0., 1.];
    let sites = || {
        vec![Site {
            vertex: 4,
            terms: vec![Term {
                joint: 0,
                arm: [0.1, 0., 0.],
                weight: 1.,
            }],
        }]
    };
    let q = |t: f64| [0., (t * 0.5).sin(), 0., (t * 0.5).cos()];
    // Compensate the rotation at both endpoints, leaving an interior bow.
    let z = 0.1 * theta.sin();
    Rig {
        times: vec![0., 0.2],
        root: vec![[0., 0., -z], [0., 0., z]],
        joints: vec![Joint {
            parent: None,
            offset: [0.; 3],
            bind: [0.; 3],
            radius: 0.1,
            rest,
            keys: Some(vec![q(-theta), q(theta)]),
        }],
        soles: [sites(), sites()],
        weight_sum: 1.,
        position_error: 0.,
    }
}

fn visit(rig: &Rig, limit: u32) -> Result<usize> {
    let curve = Interval::new(rig, 0);
    let (a, b) = (curve.points(0.), curve.points(1.));
    let mut audit = Audit {
        rig,
        target: a.clone(),
        sides: Default::default(),
        padding: 0.,
        max_error: 0.,
        pieces: 0,
        subdivisions: 0,
        max_depth: limit,
    };
    audit.visit(&curve, (0., &a), (1., &b), 0)?;
    Ok(audit.pieces)
}

#[test]
fn equal_endpoints_can_hide_a_violation_or_exhaust_a_budget() {
    assert_eq!(visit(&arc(0.), 0), Ok(1));
    let rig = arc(0.25);
    let curve = Interval::new(&rig, 0);
    assert!(length(sub(curve.points(0.)[0][0], curve.points(1.)[0][0])) < 1e-12);
    assert_eq!(visit(&rig, 0).unwrap_err().code, "sole_hold_unknown");
    assert_eq!(visit(&rig, 8).unwrap_err().code, "sole_hold_violated");
    assert!(visit(&arc(0.14), 8).unwrap() > 1);
}

#[test]
fn the_floor_is_inclusive_and_travel_is_strict_even_after_packing() {
    let mut r = Range {
        min_floor_m: -FLOOR,
        max_floor_m: FLOOR,
        peak_displacement_m: TRAVEL.next_down(),
    };
    assert!(r.inside());
    r.peak_displacement_m = TRAVEL;
    assert!(!r.inside());
    let mut rig = arc(0.);
    rig.root[1][0] = f64::from(TRAVEL.next_down() as f32);
    assert!(rig.root[1][0] > TRAVEL);
    assert_eq!(visit(&rig, 8).unwrap_err().code, "sole_hold_violated");
    rig.root[1] = [0., -FLOOR.next_up(), 0.];
    assert_eq!(visit(&rig, 8).unwrap_err().code, "sole_hold_violated");
}

#[test]
fn the_lowest_point_can_switch_between_keys() {
    let angle = 0.006;
    let mut rig = arc(angle);
    rig.root.fill([0., 0.0016, 0.]);
    for q in rig.joints[0].keys.as_mut().unwrap() {
        q.swap(1, 2);
    }
    for sole in &mut rig.soles {
        sole.push(Site {
            vertex: 5,
            terms: vec![Term {
                joint: 0,
                arm: [-0.1, 0., 0.],
                weight: 1.,
            }],
        });
    }
    // Both endpoints have a point 1 mm above the floor. Each point
    // travels only 1.2 mm, but both are 1.6 mm high halfway through.
    let curve = Interval::new(&rig, 0);
    let (a, b) = (curve.points(0.), curve.points(1.));
    assert!(a[0][0][1] < FLOOR && b[0][1][1] < FLOOR);
    assert!(length(sub(a[0][0], b[0][0])) < TRAVEL);
    assert_eq!(visit(&rig, 0).unwrap_err().code, "sole_hold_unknown");
    assert_eq!(visit(&rig, 8).unwrap_err().code, "sole_hold_violated");
}

#[test]
fn shortest_arc_and_nonuniform_seconds() {
    let mut rig = arc(0.25);
    let keys = rig.joints[0].keys.as_mut().unwrap();
    keys[1] = keys[1].map(|v| -v);
    keys.push(keys[0]);
    rig.root.push(rig.root[0]);
    rig.times.push(0.25);
    let (a, b) = (Interval::new(&rig, 0), Interval::new(&rig, 1));
    assert!(length(sub(a.points(0.5)[0][0], [0.1, 0., 0.])) < 1e-12);
    assert!((b.speed / a.speed - 4.).abs() < 1e-10);
    assert!((b.acceleration / a.acceleration - 16.).abs() < 1e-10);
}

#[test]
fn reject_incomplete_layouts_before_assurance() {
    let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
    let clip = Clip::preset("squat", 2.5).unwrap();
    let (mut frames, _) = clip.sample(&body, 8).unwrap();
    let export = |s: &[Sample]| body.glb_with_verified_soles(s, Weights::Four, || Ok(()));
    assert!(export(&[]).is_err());
    assert!(export(&frames[..1]).is_err());
    let mut data = Buffer::default();
    let mut nodes = joint_nodes(&body, &frames[0].frame);
    nodes.push(json!({"skin":0,"mesh":0}));
    let mut doc = json!({
        "nodes":nodes, "animations":[animation(&mut data,&frames)],
        "skins":[{"skeleton":0,"joints":(0..crate::JOINTS).collect::<Vec<_>>(),
            "inverseBindMatrices":body.inverse_binds(&mut data)}],
        "meshes":[{"primitives":[{"attributes":{}}]}]
    });
    let mut ids = Vec::new();
    let mut shares = Vec::new();
    for row in body.skin() {
        let (js, ws) = row.compact();
        ids.extend_from_slice(&js);
        shares.push(ws);
    }
    let attrs = &mut doc["meshes"][0]["primitives"][0]["attributes"];
    attrs["POSITION"] = json!(data.floats(
        body.vertices().iter().copied().map(y_up),
        "VEC3",
        true,
        true
    ));
    attrs["JOINTS_0"] = json!(data.write(&ids, "VEC4", 5121, body.vertices().len(), Some(34962)));
    let valid =
        |data: &Buffer, doc: &Value| Rig::read(&body, data, doc, &frames, Weights::Four).is_some();
    assert!(!valid(&data, &doc));
    doc["meshes"][0]["primitives"][0]["attributes"]["WEIGHTS_0"] =
        json!(data.floats(shares, "VEC4", true, false));
    let rig = Rig::read(&body, &data, &doc, &frames, Weights::Four).unwrap();
    let i = rig.soles[0][0].vertex;
    let count = body.vertices().len();
    let pos = data.bin.len() - (count - i) * 16;
    let saved = data.bin[pos..pos + 16].to_vec();
    data.bin[pos..pos + 16].fill(0);
    assert!(!valid(&data, &doc));
    data.bin[pos..pos + 16].copy_from_slice(&saved);
    let mut extra = doc.clone();
    let attrs = &mut extra["meshes"][0]["primitives"][0]["attributes"];
    attrs["JOINTS_1"] = attrs["JOINTS_0"].clone();
    attrs["WEIGHTS_1"] = attrs["WEIGHTS_0"].clone();
    assert!(!valid(&data, &extra));
    assert!(valid(&data, &doc));
    // Truncate the active weight view before appending any morph data.
    let end = data.bin.pop().unwrap();
    assert!(!valid(&data, &doc));
    data.bin.push(end);
    let other = body.vertices().iter().position(|p| p[2] > 1.).unwrap();
    for (index, height, ok) in [(other, 0.005, true), (i, 0., true), (i, 0.005, false)] {
        let mut changed = doc.clone();
        let shifts = (0..count).map(|j| [0., 0., if j == index { height } else { 0. }]);
        let target = data.sparse_delta(shifts, count, true);
        changed["meshes"][0]["primitives"][0]["targets"] = json!([{"POSITION":target}]);
        assert_eq!(valid(&data, &changed), ok);
    }
    doc["animations"][0]["samplers"][0]["interpolation"] = json!("STEP");
    assert!(!valid(&data, &doc));
    doc["animations"][0]["samplers"][0]["interpolation"] = json!("LINEAR");
    frames[2].time_s = frames[1].time_s.next_up();
    assert_eq!(export(&frames).unwrap_err().code, "invalid_clip");
}
