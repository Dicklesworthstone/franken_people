//! Read the delivered GLB and the CLI receipt independently.
#![forbid(unsafe_code)]
use franken_people::{Body, Clip, EXAMPLE_ADULT, Weights, parse};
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
fn the_native_exports_keep_the_shared_clip_warning_and_clock() {
    let input: Value = serde_json::from_slice(include_bytes!("playback_clip.json")).unwrap();
    let warning = input["note"].clone();
    let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
    let (samples, _) = Clip::decode(input).unwrap().sample(&body, 10).unwrap();
    let mut playback = None;
    let mut check = |bytes: Vec<u8>| {
        let word = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!(&bytes[..4], b"glTF");
        assert_eq!((word(4), word(8)), (2, bytes.len()));
        assert_eq!(&bytes[16..20], b"JSON");
        let end = 20 + word(12);
        let doc: Value = serde_json::from_slice(&bytes[20..end]).unwrap();
        assert_eq!(&bytes[end + 4..end + 8], b"BIN\0");
        assert_eq!(end + 8 + word(end), bytes.len());
        let extras = &doc["asset"]["extras"];
        assert_eq!(extras["note"], warning);
        let fields = &extras["playback"];
        assert_eq!(fields["source"]["kind"], "bare");
        assert_eq!(fields["fit_id"], body.person().id);
        assert_eq!(fields["scope"], "kinematics_only");
        assert_eq!(fields["inherited_evidence"], false);
        assert_eq!(fields["samples"], 3);
        assert_eq!(playback.get_or_insert_with(|| fields.clone()), fields);
        let samplers = doc["animations"][0]["samplers"].as_array().unwrap();
        assert!(!samplers.is_empty());
        for sampler in samplers {
            let index = |v: &Value| v.as_u64().unwrap() as usize;
            let acc = &doc["accessors"][index(&sampler["input"])];
            let view = &doc["bufferViews"][index(&acc["bufferView"])];
            assert_eq!(acc["componentType"], 5126);
            assert_eq!(acc["type"], "SCALAR");
            assert_eq!(acc["count"], 3);
            assert_eq!(view["buffer"], 0);
            assert_eq!(view["byteStride"].as_u64().unwrap_or(4), 4);
            let offset = |v: &Value| v["byteOffset"].as_u64().unwrap_or(0) as usize;
            let start = end + 8 + offset(view) + offset(acc);
            for (i, time) in [0_f32, 0.1, 0.2].into_iter().enumerate() {
                assert_eq!(word(start + 4 * i), time.to_bits() as usize);
            }
        }
    };
    check(body.glb(&samples, Weights::Four).unwrap());
    check(body.glb(&samples, Weights::All).unwrap());
    check(body.portrait_glb(&samples).unwrap());
    check(body.person_glb(&samples).unwrap());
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
    assert_eq!(playback["delivery"]["status"], "unverified");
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
    assert!(text.contains("Two-sole hold    unverified"));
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
fn sole_verification_applies_to_this_output_and_this_clock_only() {
    let root = tempfile::Builder::new()
        .prefix("sole-hold-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap()
        .keep();
    let request = |motion: &str, fps: &str, name: &str, extra: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_people"))
            .args([
                "animate",
                "--example",
                "adult",
                "--motion",
                motion,
                "--seconds",
                "2.5",
                "--fps",
                fps,
                "--verify-sole-hold",
                "--json",
                "-o",
                name,
            ])
            .args(extra)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    for (motion, fps, name, code) in [
        ("squat", "8", "lo.glb", "sole_hold_violated"),
        ("walk", "24", "walk.glb", "usage"),
        ("squat", "24", "motion.json", "invalid_format"),
    ] {
        let output = request(motion, fps, name, &[]);
        assert!(!output.status.success());
        let error: Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(error["error"]["code"], code, "{error}");
        if fps == "8" {
            assert!(
                error["error"]["message"]
                    .as_str()
                    .unwrap()
                    .contains("interval")
            );
            assert!(error["error"]["hint"].as_str().unwrap().contains("--fps"));
        }
        assert!(!root.join(name).exists());
    }
    let output = request("squat", "24", "hi.glb", &["--full-weights"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let receipt: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(receipt["data"]["sole_hold"], "verified");
    let raw = fs::read(root.join("hi.glb")).unwrap();
    let n = u32::from_le_bytes(raw[12..16].try_into().unwrap()) as usize;
    let gltf: Value = serde_json::from_slice(&raw[20..20 + n]).unwrap();
    let result = &gltf["asset"]["extras"]["soleMotion"]["delivery"];
    assert_eq!(
        result,
        &receipt["data"]["artifact"]["sole_motion"]["delivery"]
    );
    assert_eq!(result["status"], "verified");
    assert_eq!(result["fps"], 24);
    assert_eq!(result["key_intervals"], 60);
    for side in ["L", "R"] {
        let bound = &result[side]["bound"];
        assert!(bound["peak_displacement_m"].as_f64().unwrap() < 0.002);
        assert!(bound["min_floor_m"].as_f64().unwrap() >= -0.0015);
        assert!(bound["max_floor_m"].as_f64().unwrap() <= 0.0015);
    }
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
