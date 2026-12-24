//! Check the pelvis, posterior thigh and both ends of each bone reaching the knee.
//! A bend of the ankle can uncover the distal fibula even when the head is covered.
//! Check the whole muscle layer too. The proximal quadriceps can escape
//! the front of the pelvis while the femur stays completely covered.
//! This does not assert bone separation or resolve joint contact.
#![forbid(unsafe_code)]
use franken_people::{
    Body, Clip, EXAMPLE_ADULT, EXAMPLE_CHILD, EXAMPLE_MUSCULAR, Pose,
    atlas::{Atlas, Registration},
    parse,
};
use std::collections::BTreeSet;

#[test]
fn articulated_knees_keep_the_registered_surfaces_inside() {
    check_surfaces(&[
        EXAMPLE_ADULT,
        EXAMPLE_MUSCULAR,
        "26y woman 165cm 60kg",
        EXAMPLE_CHILD,
        "8y boy 128cm 26kg",
    ]);
}

#[test]
fn articulated_knees_keep_the_registered_surfaces_inside_across_proportions() {
    check_surfaces(&[
        "36y man 160cm 100kg 38% body fat",
        "28y woman 187.96cm 55kg 18% body fat",
        "28y man 178cm 78kg",
        "40y man 178cm 130kg",
        "25y woman 175cm 48kg",
    ]);
}

fn check_surfaces(examples: &[&str]) {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/anatomy.fpsolid"
    ))
    .unwrap();
    let atlas = Atlas::open(&bytes).unwrap();
    // Keep the high counterbalancing reach and deep bend independent of
    // any changes to the everyday squat preset.
    let clip: Clip = serde_json::from_str(include_str!("deep-squat.json")).unwrap();
    let bottom = clip.at(1.25).unwrap();
    for side in ["left", "right"] {
        for (joint, degrees) in [("hip", 111.), ("knee", 116.), ("shoulder", 118.)] {
            assert_eq!(bottom.angle(&format!("{side}.{joint}")), degrees);
        }
    }
    // Keep the named posterior thigh checks even if the atlas changes
    // its layer assignments. Bind each surface only once per fit.
    let mut ids: BTreeSet<_> = atlas
        .elements()
        .iter()
        .filter(|e| e.layer == "muscle")
        .map(|e| e.id.clone())
        .collect();
    assert_eq!(ids.len(), 53);
    ids.insert("PUBIC_SYMPHYSIS".to_owned());
    for side in ["L", "R"] {
        for part in [
            "FEMUR",
            "TIBIA",
            "FIBULA",
            "PATELLA",
            "ADDUCTOR_MAGNUS",
            "BICEPS_FEMORIS_LONG_HEAD",
            "BICEPS_FEMORIS_SHORT_HEAD",
            "HIP_BONE",
            "ACETABULAR_CARTILAGE",
            "ACETABULAR_LABRUM",
            "SACROILIAC_CARTILAGE",
        ] {
            ids.insert(format!("{part}_{side}"));
        }
    }
    let mut failures = Vec::new();
    for &desc in examples {
        let body = Body::fit(&parse(desc).unwrap()).unwrap();
        let registration = Registration::new(&body);
        let mut parts = Vec::new();
        for id in &ids {
            let element = atlas.element(id).unwrap();
            let rows = registration.bind(element, &atlas.mesh(id).unwrap());
            assert!(!rows.is_empty());
            assert_eq!(rows.len(), element.vertices);
            parts.push((id, rows));
        }
        let mut asymmetric = Pose::preset("stand").unwrap();
        asymmetric.set("left.knee", 130.).unwrap();
        asymmetric.set("right.knee", 60.).unwrap();
        for (name, pose) in [
            ("stand", Pose::preset("stand").unwrap()),
            ("seated", Pose::preset("seated").unwrap()),
            ("squat", Pose::preset("squat").unwrap()),
            ("deep", bottom.clone()),
            ("reach", Pose::preset("reach").unwrap()),
            ("balanced", clip.pose_at(&body, 1.25).unwrap()),
            ("asymmetric", asymmetric),
        ] {
            let frame = body.pose(&pose).unwrap();
            let skin = body.collider(&frame).unwrap();
            for (id, rows) in &parts {
                let points = registration.pose(rows, &frame).unwrap();
                let result = skin.containment(&points, points.len()).unwrap();
                assert_eq!(result.tested, rows.len());
                if result.outside != 0 || result.ambiguous != 0 {
                    failures.push(format!("{desc} {name} {id} {result:?}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
