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

#[test]
fn a_warning_travels_with_the_keys_when_the_subject_and_clock_change() {
    let root = tempfile::Builder::new()
        .prefix("warning-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap()
        .keep();
    let note = "Synthetic motion. No injury estimate. é 🖐";
    // The binding test replays these exact bytes too.
    fs::write(root.join("bare.json"), include_bytes!("playback_clip.json")).unwrap();
    let take = |command: &str, who: &str, path: &str, fps: &str, file: &str| -> Value {
        let bytes = run(
            &root,
            &[
                command,
                "--example",
                who,
                "--clip",
                path,
                "--fps",
                fps,
                "-o",
                file,
                "--json",
            ],
        );
        let response: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(response["ok"], true);
        let data = &response["data"];
        assert_eq!(data["note"], note);
        assert_eq!(data["playback"]["fit_id"], data["person"]["id"]);
        assert_eq!(data["playback"]["scope"], "kinematics_only");
        assert_eq!(data["playback"]["inherited_evidence"], false);
        data["playback"].clone()
    };
    let original = take("animate", "adult", "bare.json", "10", "motion.json");
    assert_eq!(original["source"]["kind"], "bare");
    assert!(original["retargeted"].is_null());
    let mut saved: Value =
        serde_json::from_slice(&fs::read(root.join("motion.json")).unwrap()).unwrap();
    assert_eq!(saved["clip"]["note"], note);
    assert_eq!(saved["report"]["note"], note);
    assert_eq!(saved["report"]["playback"], original);
    saved["report"] = serde_json::json!({"note":"wrong", "loads":1, "inherited_evidence":true});
    fs::write(root.join("untrusted.json"), saved.to_string()).unwrap();
    for command in ["animate", "portrait"] {
        let name = format!("{command}.glb");
        let replay = take(command, "woman", "untrusted.json", "20", name.as_str());
        assert_eq!(replay["source"]["kind"], "motion_document");
        assert_eq!(replay["source"]["fit_id"], original["fit_id"]);
        assert_eq!(replay["source"]["model"], saved["model"]);
        assert_eq!(replay["source"]["basis_sha256"], saved["basis_sha256"]);
        assert_eq!(replay["source"]["fps"], 10);
        assert_eq!(replay["fps"], 20);
        assert_eq!(replay["rate_changed"], true);
        assert_eq!(replay["retargeted"], true);
        assert_eq!(replay["clip_edited"], false);
        assert_eq!(replay["samples"], 5);
        let bytes = fs::read(root.join(&name)).unwrap();
        assert_eq!(&bytes[..4], b"glTF");
        let read = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!(read(4), 2);
        assert_eq!(read(8), bytes.len());
        assert_eq!(&bytes[16..20], b"JSON");
        let doc: Value = serde_json::from_slice(&bytes[20..20 + read(12)]).unwrap();
        let fields = &doc["asset"]["extras"];
        assert_eq!(fields["playback"], replay);
        assert_eq!(fields["note"], note);
        assert!(fields.get("loads").is_none());
    }
    let old = saved.as_object_mut().unwrap();
    old.remove("basis_sha256");
    old.remove("model");
    fs::write(root.join("unpinned.json"), saved.to_string()).unwrap();
    let p = take("animate", "woman", "unpinned.json", "10", "unpinned.glb");
    assert_eq!(p["source"]["fit_id"], original["fit_id"]);
    assert!(p["source"]["model"].is_null() && p["source"]["basis_sha256"].is_null());
    assert_eq!(p["retargeted"], true);
    assert_eq!(p["rate_changed"], false);
}
