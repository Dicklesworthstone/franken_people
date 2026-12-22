//! Check the pelvis, posterior thigh and both ends of each bone reaching the knee.
//! A bend of the ankle can uncover the distal fibula even when the head is covered.
//! This does not assert bone separation or resolve joint contact.
#![forbid(unsafe_code)]
use franken_people::{
    Body, Clip, EXAMPLE_ADULT, EXAMPLE_CHILD, EXAMPLE_MUSCULAR, Pose,
    atlas::{Atlas, Registration},
    parse,
};

#[test]
fn articulated_knees_keep_the_registered_surfaces_inside() {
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
    for desc in [
        EXAMPLE_ADULT,
        EXAMPLE_MUSCULAR,
        "26y woman 165cm 60kg",
        EXAMPLE_CHILD,
        "8y boy 128cm 26kg",
        "36y man 160cm 100kg 38% body fat",
        "28y woman 187.96cm 55kg 18% body fat",
    ] {
        let body = Body::fit(&parse(desc).unwrap()).unwrap();
        let registration = Registration::new(&body);
        let mut parts = Vec::new();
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
                let id = format!("{part}_{side}");
                let element = atlas.element(&id).unwrap();
                let mesh = atlas.mesh(&id).unwrap();
                let rows = registration.bind(element, &mesh);
                assert!(!rows.is_empty());
                assert_eq!(rows.len(), element.vertices);
                parts.push((id, rows));
            }
        }
        let id = "PUBIC_SYMPHYSIS";
        let element = atlas.element(id).unwrap();
        let midline = registration.bind(element, &atlas.mesh(id).unwrap());
        assert!(!midline.is_empty());
        assert_eq!(midline.len(), element.vertices);
        parts.push((id.to_owned(), midline));
        let mut asymmetric = Pose::preset("stand").unwrap();
        asymmetric.set("left.knee", 130.).unwrap();
        asymmetric.set("right.knee", 60.).unwrap();
        for (name, pose) in [
            ("stand", Pose::preset("stand").unwrap()),
            ("seated", Pose::preset("seated").unwrap()),
            ("squat", Pose::preset("squat").unwrap()),
            ("deep", bottom.clone()),
            ("balanced", clip.pose_at(&body, 1.25).unwrap()),
            ("asymmetric", asymmetric),
        ] {
            let frame = body.pose(&pose).unwrap();
            let skin = body.collider(&frame).unwrap();
            for (id, rows) in &parts {
                let points = registration.pose(rows, &frame).unwrap();
                let result = skin.containment(&points, points.len()).unwrap();
                assert_eq!(result.tested, rows.len());
                assert_eq!(
                    (result.outside, result.ambiguous),
                    (0, 0),
                    "{desc} {name} {id} {result:?}"
                );
            }
        }
    }
}
