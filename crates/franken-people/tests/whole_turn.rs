//! Turning the whole body, and the note that a clip carries.
#![forbid(unsafe_code)]
use franken_people::{
    Body, Clip, EXAMPLE_ADULT, EXAMPLE_CHILD, Easing, Key, Point, Pose, Support, annotate, parse,
};

fn distance(a: Point, b: Point) -> f64 {
    let [x, y, z] = std::array::from_fn(|i| a[i] - b[i]);
    x.hypot(y).hypot(z)
}

/// Lying on the back: up becomes backwards and the front looks up.
const SUPINE: [f64; 4] = [
    -std::f64::consts::FRAC_1_SQRT_2,
    0.,
    0.,
    std::f64::consts::FRAC_1_SQRT_2,
];

fn free(rotation_xyzw: Option<[f64; 4]>) -> Pose {
    Pose {
        support: Support::Free,
        rotation_xyzw,
        ..Pose::default()
    }
}

#[test]
fn a_whole_body_turn_lays_the_person_down_without_bending_anything() {
    for request in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
        let body = Body::fit(&parse(request).unwrap()).unwrap();
        let mut bent = free(None);
        for control in ["left.knee=40", "right.shoulder=70", "pelvis=20", "neck=30"] {
            bent.edit(control).unwrap();
        }
        let up = body.pose(&bent).unwrap();
        bent.rotation_xyzw = Some(SUPINE);
        let down = body.pose(&bent).unwrap();
        let root = up.heads()[0];
        assert_eq!(root, down.heads()[0]);
        for (a, b) in up.heads().iter().zip(down.heads()) {
            let turned = [a[0] - root[0], a[2] - root[2], -(a[1] - root[1])];
            let moved: Point = std::array::from_fn(|i| b[i] - root[i]);
            assert!(distance(turned, moved) < 1e-9, "{turned:?} {moved:?}");
        }
        for i in 1..body.joints().len() {
            assert_eq!(up.local_orientation(i), down.local_orientation(i));
        }
        // The whole skin fits in a layer that is far thinner than the person is tall.
        let skin = body
            .skin_frame(&body.pose(&free(Some(SUPINE))).unwrap())
            .unwrap();
        let ends = |k: usize| {
            skin.iter()
                .fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], p| {
                    [a.min(p[k]), b.max(p[k])]
                })
        };
        let ([low, high], [foot, head]) = (ends(2), ends(1));
        assert!((head - foot - body.person().height_m).abs() < 0.01);
        assert!(high - low < 0.35 * (head - foot));
    }
}

#[test]
fn a_whole_body_turn_needs_free_feet_and_a_unit_quaternion() {
    assert!(free(Some(SUPINE)).validate().is_ok());
    for (rotation, code) in [
        ([0., 0., 0., 0.], "invalid_rotation"),
        ([0.5, 0., 0., 0.5], "invalid_rotation"),
        ([f64::NAN, 0., 0., 1.], "invalid_rotation"),
    ] {
        assert_eq!(free(Some(rotation)).validate().unwrap_err().code, code);
    }
    let mut planted = free(Some(SUPINE));
    planted.support = Support::Both;
    assert_eq!(planted.validate().unwrap_err().code, "invalid_support");
    // Poses written before this field existed keep their exact form.
    let text = serde_json::to_string(&free(None)).unwrap();
    assert!(!text.contains("rotation"), "{text}");
}

#[test]
fn a_clip_turns_the_body_the_shorter_way_round() {
    let key = |time_s, rotation| Key {
        time_s,
        pose: free(rotation),
    };
    let half = std::f64::consts::FRAC_PI_8;
    for sign in [1., -1.] {
        let clip = Clip {
            keys: vec![key(0., None), key(1., Some(SUPINE.map(|x| sign * x)))],
            easing: Easing::Linear,
            ..Clip::default()
        };
        let q = clip.at(0.5).unwrap().rotation_xyzw.unwrap();
        let expected = [-half.sin(), 0., 0., half.cos()];
        let agreement: f64 = q.iter().zip(expected).map(|(a, b)| a * b).sum();
        assert!((agreement.abs() - 1.).abs() < 1e-12, "{sign} {q:?}");
    }
}

#[test]
fn a_note_is_kept_and_an_endless_one_is_refused() {
    let mut clip = Clip::preset("reach", 1.).unwrap();
    clip.note = Some("Not a measurement.".into());
    let text = serde_json::to_string(&clip).unwrap();
    let back: Clip = serde_json::from_str(&text).unwrap();
    assert_eq!(back.note, clip.note);
    clip.note = Some("x".repeat(2001));
    assert_eq!(clip.validate().unwrap_err().code, "invalid_clip");
}

#[test]
fn replay_metadata_in_the_detailed_head_and_person_matches_the_actual_samples() {
    let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
    let source = parse("26y woman 165cm 60kg").unwrap().resolve().unwrap();
    let warning = "Synthetic motion. No injury estimate. é 🖐";
    let clip = Clip::decode(serde_json::json!({
        "schema": "frankenpeople.motion/1", "request": source.request, "fps": 10,
        "report": {"note":"discard this", "force_n":1, "inherited_evidence":true},
        "clip": {"note":warning, "keys":[
            {"time_s":0., "pose":{"support":"free"}},
            {"time_s":0.071, "pose":{"support":"free", "angles_deg":{"jaw":2}}},
            {"time_s":0.23, "pose":{"support":"free", "angles_deg":{"jaw":3}}}
        ]}
    }))
    .unwrap();
    let (samples, _) = clip.sample(&body, 20).unwrap();
    assert_eq!(samples.len(), 7);
    let mut first = None;
    for export in [Body::portrait_glb, Body::person_glb] {
        let bytes = export(&body, &samples).unwrap();
        let word = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!(&bytes[..4], b"glTF");
        assert_eq!((word(4), word(8)), (2, bytes.len()));
        assert_eq!(&bytes[16..20], b"JSON");
        let doc: serde_json::Value = serde_json::from_slice(&bytes[20..20 + word(12)]).unwrap();
        let extras = &doc["asset"]["extras"];
        assert_eq!(extras["note"], warning);
        assert!(extras.get("force_n").is_none() && extras.get("loads").is_none());
        let p = &extras["playback"];
        assert_eq!(p["source"]["fit_id"], source.id);
        assert_eq!(p["source"]["fps"], 10);
        assert_eq!(p["fit_id"], body.person().id);
        assert_eq!(p["fps"], 20);
        assert_eq!(p["samples"], samples.len());
        assert_eq!(p["retargeted"], true);
        assert_eq!(p["rate_changed"], true);
        assert_eq!(p["inherited_evidence"], false);
        assert_eq!(p["scope"], "kinematics_only");
        assert_eq!(first.get_or_insert_with(|| p.clone()), p);
    }
}

#[test]
fn a_note_stays_with_the_exported_file_and_changes_nothing_else() {
    let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
    let plain = body.posed_glb(&body.bind_frame()).unwrap();
    let noted = annotate(&plain, "Not a measurement.").unwrap();
    let parts = |glb: &[u8]| {
        let word = |i: usize| u32::from_le_bytes(glb[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!((&glb[..4], word(8)), (&b"glTF"[..], glb.len()));
        let end = 20 + word(12);
        assert_eq!((word(end), end % 4), (glb.len() - end - 8, 0));
        let doc: serde_json::Value = serde_json::from_slice(&glb[20..end]).unwrap();
        (doc, glb[end..].to_vec())
    };
    let ((mut before, a), (after, b)) = (parts(&plain), parts(&noted));
    assert_eq!(after["asset"]["extras"]["note"], "Not a measurement.");
    before["asset"]["extras"]["note"] = "Not a measurement.".into();
    assert_eq!((before, a), (after, b));
    assert!(annotate(&plain[..100], "x").is_err());
    assert!(annotate(b"not a model", "x").is_err());
}

/// Loads would count the ground under the feet only, and a lying person rests on the back.
#[test]
fn loads_refuse_a_body_that_does_not_stand_on_its_feet() {
    let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
    let mut pose = Pose {
        support: Support::Free,
        ..Pose::default()
    };
    let clip = |pose: &Pose| Clip {
        keys: [0., 0.5]
            .map(|time_s| Key {
                time_s,
                pose: pose.clone(),
            })
            .into(),
        ..Clip::default()
    };
    assert!(body.loads(&clip(&pose), 24, &[], || Ok(())).is_ok());
    pose.rotation_xyzw = Some([-0.5_f64.sqrt(), 0., 0., 0.5_f64.sqrt()]);
    let refused = body.loads(&clip(&pose), 24, &[], || Ok(())).unwrap_err();
    assert_eq!(refused.code, "outside_model");
}
