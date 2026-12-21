//! Check both ends of the bones that reach the knee. A bend of the ankle
//! can uncover the distal fibula even when the head is inside the skin.
//! This does not assert bone separation or resolve joint contact.
#![forbid(unsafe_code)]
use franken_people::{
    Body, EXAMPLE_ADULT, EXAMPLE_CHILD, EXAMPLE_MUSCULAR, Pose,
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
            for bone in ["FEMUR", "TIBIA", "FIBULA", "PATELLA"] {
                let id = format!("{bone}_{side}");
                let element = atlas.element(&id).unwrap();
                let mesh = atlas.mesh(&id).unwrap();
                let rows = registration.bind(element, &mesh);
                assert!(!rows.is_empty());
                assert_eq!(rows.len(), element.vertices);
                parts.push((id, rows));
            }
        }
        let mut asymmetric = Pose::preset("stand").unwrap();
        asymmetric.set("left.knee", 130.).unwrap();
        asymmetric.set("right.knee", 60.).unwrap();
        for (name, pose) in [
            ("seated", Pose::preset("seated").unwrap()),
            ("squat", Pose::preset("squat").unwrap()),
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
