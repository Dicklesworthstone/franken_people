//! Read the delivered GLB and the CLI receipt independently.
#![forbid(unsafe_code)]
use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn run(root: &Path, args: &[&str]) -> Vec<u8> {
    let output = Command::new(env!("CARGO_BIN_EXE_people"))
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "people {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

#[test]
fn surface_animation_publishes_the_same_playback_measurements_it_packs() {
    let root = tempfile::Builder::new()
        .prefix("playback-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap()
        .keep();
    let base = [
        "animate",
        "--example",
        "adult",
        "--motion",
        "squat",
        "--seconds",
        "2.5",
        "--fps",
        "8",
    ];
    let read = |extra: &[&str]| -> Value {
        let mut args = base.to_vec();
        args.extend_from_slice(extra);
        args.push("--json");
        let data: Value = serde_json::from_slice(&run(&root, &args)).unwrap();
        assert_eq!(data["ok"], true);
        data["data"]["artifact"].clone()
    };
    let dry = read(&["--dry-run", "-o", "squat.glb"]);
    assert_eq!(dry["published"], false);
    assert!(!root.join("squat.glb").exists());
    let published = read(&["-o", "squat.glb"]);
    assert_eq!(published["published"], true);
    assert_eq!(published["sha256"], dry["sha256"]);
    let bytes = fs::read(root.join("squat.glb")).unwrap();
    assert_eq!(&bytes[..4], b"glTF");
    let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let gltf: Value = serde_json::from_slice(&bytes[20..20 + len]).unwrap();
    let playback = &gltf["asset"]["extras"]["soleMotion"];
    assert_eq!(playback, &published["sole_motion"]);
    assert_eq!(playback, &dry["sole_motion"]);
    for side in ["L", "R"] {
        let keys = &playback[side]["keys"];
        let between = &playback[side]["midpoints"];
        assert_eq!(keys["samples"], 21);
        assert_eq!(between["samples"], 20);
        assert!(keys["peak_displacement_m"].as_f64().unwrap() < 1e-6);
        assert!(between["peak_displacement_m"].as_f64().unwrap() > 0.002);
        assert!(between["min_floor_m"].as_f64().unwrap() < -0.0015);
    }
    let mut args = base.to_vec();
    args.extend(["-o", "full.glb", "--full-weights", "--dry-run"]);
    let text = String::from_utf8(run(&root, &args)).unwrap();
    assert!(text.contains("Sole estimates in mm"));
    assert!(text.contains("L half steps") && text.contains("R half steps"));
    assert!(text.contains("Would create full.glb"));
    assert!(!root.join("full.glb").exists());
    // A saved motion document has no exported surface to interpolate.
    let document = read(&["--dry-run", "-o", "squat.json"]);
    assert_eq!(document["published"], false);
    assert!(document.get("sole_motion").is_none());
    assert!(read(&[]).is_null());
}
