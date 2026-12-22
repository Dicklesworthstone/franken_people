//! Compare the named bind tapes and arbitrary cuts across the CLI boundary.
#![forbid(unsafe_code)]
use franken_people::{BASIS_SHA256, MODEL_VERSION, Pose, SUBJECT_SCHEMA};
use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn measure(args: &[&str], document: Option<&Value>) -> Result<Value, Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_people"))
        .args(["measure", "--json"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(doc) = document {
        let mut input = child.stdin.take().unwrap();
        input.write_all(doc.to_string().as_bytes()).unwrap();
    }
    let result = child.wait_with_output().unwrap();
    if !result.status.success() {
        assert!(result.stdout.is_empty());
        let mut response: Value = serde_json::from_slice(&result.stderr).unwrap();
        assert_eq!(response["ok"], false);
        return Err(response["error"].take());
    }
    let mut response: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(response["ok"], true);
    Ok(response["data"].take())
}

#[test]
fn a_bind_plane_recovers_the_exact_named_ring() {
    for example in ["adult", "child"] {
        let all = measure(&["--example", example, "--paths"], None).unwrap();
        let tape = &all["sections"][2];
        assert_eq!(tape["name"], "waist_m");
        let origin = tape["plane"]["origin_m"]
            .as_array()
            .unwrap()
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let cut = measure(
            &["--example", example, "--section", &origin, "--paths"],
            None,
        )
        .unwrap();
        assert_eq!(cut["schema"], "frankenpeople.section/1");
        for field in ["id", "model", "basis_sha256", "posture"] {
            assert_eq!(cut[field], all[field]);
        }
        assert_eq!(cut["frame"], "fitted_bind");
        assert_eq!(cut.get("pose"), Some(&Value::Null));
        assert_eq!(cut["units"], "m");
        assert_eq!(cut["section"]["plane"], tape["plane"]);
        assert_eq!(cut["section"]["open_components"], 0);
        let rings: Vec<_> = cut["section"]["rings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["contains_origin"] == true)
            .collect();
        assert_eq!(rings, [&tape["ring"]]);
    }
}

#[test]
fn a_signed_coordinate_list_is_one_argument() {
    // The first component of a measured origin can be a tiny negative
    // roundoff residue. Preserve the exact decimal sent by the caller.
    let with_spaces = measure(
        &[
            "--example",
            "adult",
            "--section",
            "-1.5e-18,0,1",
            "--normal",
            "-1,0,0",
        ],
        None,
    )
    .unwrap();
    let attached = measure(
        &[
            "--example",
            "adult",
            "--section=-1.5e-18,0,1",
            "--normal=-1,0,0",
        ],
        None,
    )
    .unwrap();
    assert_eq!(with_spaces, attached);
    assert_eq!(
        attached["section"]["plane"],
        json!({"origin_m":[-1.5e-18,0.,1.],"normal":[-1.,0.,0.]})
    );
    for invalid in ["--normal", "-1,-2", "-1,0,0,0", "-1,no,0"] {
        let error = measure(&["--example", "adult", "--section", invalid], None).unwrap_err();
        assert_eq!(error["code"], "usage");
    }
}

#[test]
fn a_saved_posture_is_resolved_and_preserved() {
    let pose = Pose::preset("seated").unwrap();
    let doc = json!({
        "schema": SUBJECT_SCHEMA,
        "request": franken_people::parse(franken_people::EXAMPLE_ADULT).unwrap(),
        "pose": pose,
    });
    let args = ["--input", "-", "--section", "0,0,1", "--preset", "saved"];
    let saved = measure(&args, Some(&doc)).unwrap();
    let preset = measure(
        &[
            "--example",
            "adult",
            "--section",
            "0,0,1",
            "--preset",
            "seated",
        ],
        None,
    )
    .unwrap();
    assert_eq!(saved["basis_sha256"], BASIS_SHA256);
    assert_eq!(saved["model"], MODEL_VERSION);
    assert_eq!(saved["frame"], "posed");
    assert_eq!(saved["posture"], "saved");
    assert_eq!(saved["pose"], json!(pose));
    assert_eq!(preset["posture"], "seated");
    for field in ["section", "pose", "id"] {
        assert_eq!(saved[field], preset[field]);
    }
    let mut other = doc;
    other["pose"] = json!(Pose::preset("stand").unwrap());
    let standing = measure(&args, Some(&other)).unwrap();
    assert_eq!(standing["id"], saved["id"]);
    assert_eq!(standing["posture"], "saved");
    assert_eq!(standing["pose"], other["pose"]);
    assert_ne!(standing["section"], saved["section"]);
    let invalid = [
        "--example",
        "adult",
        "--section",
        "0,0,1",
        "--normal",
        "0,0,0",
    ];
    assert_eq!(
        measure(&invalid, None).unwrap_err()["code"],
        "invalid_plane"
    );
}
