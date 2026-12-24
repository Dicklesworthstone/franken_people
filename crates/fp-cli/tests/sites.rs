//! Exercise the public capture, replay and inverse on the joined nail surface.
#![forbid(unsafe_code)]
use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn sites(args: &[&str], request: &Value) -> Result<Value, Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_people"))
        .args(["sites", "--sites", "-", "--json"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(request.to_string().as_bytes()).unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    if !output.status.success() {
        assert!(output.stdout.is_empty(), "a failed replay published data");
        let mut error: Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(error["ok"], false);
        assert_eq!(error["exit"], output.status.code().unwrap());
        return Err(error["error"].take());
    }
    let mut reply: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(reply["ok"], true);
    assert_eq!(reply["command"], "sites");
    assert_eq!(reply["data"]["schema"], "frankenpeople.sites/1");
    Ok(reply["data"].take())
}

#[test]
fn a_saved_fingertip_survives_the_walk_and_returns_through_the_nail() {
    // The query was recorded on this pose, before the relaxed stand changed.
    let stand = [
        "--example",
        "adult",
        "--pose-file",
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../franken-people/tests/finger-curl-start.json"
        ),
    ];
    let capture = json!({
        "target":"person", "sites":[{"name":"tip", "address":{
            "kind":"capture", "point_m":[0.32149080, -0.11334211, 0.68824811],
            "uncertainty_m":0.0001
        }}]
    });
    let at_rest = sites(&stand, &capture).unwrap();
    let row = &at_rest["sites"][0];
    let hit = &row["capture"];
    let site = &hit["site"];
    assert_eq!(site, &row["trace"]["site"]);
    assert_eq!(site["side"], "left");
    assert_eq!(site["uncertainty_m"], 0.0001);
    assert_eq!(
        hit["pose_sha256"],
        row["trace"]["samples"][0]["pose_sha256"]
    );
    assert!(row["trace"]["samples"][0]["source"]["motion"].is_null());
    let saved = json!({
        "target":"person", "sites":[{"name":"tip", "address":{"kind":"saved","site":site},
            "loads":[{"sample":2,"load":{"force_n":[1,2,3],"origin_m":[0,0,0]}}]
        }]
    });
    let walk = [
        "--example",
        "adult",
        "--motion",
        "walk",
        "--seconds",
        "1",
        "--fps",
        "8",
    ];
    let followed = sites(&walk, &saved).unwrap();
    let tracked = &followed["sites"][0];
    let trace = &tracked["trace"];
    assert!(tracked["capture"].is_null());
    assert_eq!(&trace["site"], site);
    assert_eq!(trace["samples"].as_array().unwrap().len(), 9);
    let load = &tracked["loads"][0];
    assert_eq!(&load["site"], site);
    assert_eq!(load["pose_sha256"], trace["samples"][2]["pose_sha256"]);
    assert_eq!(load["playback"], trace["playback"]);
    assert_eq!(load["playback"]["scope"], "kinematics_only");
    assert_eq!(load["playback"]["fit_id"], site["surface"]["fit_id"]);
    assert!(load["power"]["vertex_w"].is_number());
    let map = &trace["mapping"];
    assert_eq!(map["coverage"], "mapped");
    assert_eq!(map["mesh"], "nails");
    let mut inverse = saved.clone();
    inverse["sites"][0]["address"] = json!({"kind":"inverse","mapping":map});
    assert_eq!(sites(&walk, &inverse).unwrap(), followed);

    let foreign = [
        "--example",
        "child",
        "--motion",
        "walk",
        "--seconds",
        "1",
        "--fps",
        "8",
    ];
    assert_eq!(
        sites(&foreign, &saved).unwrap_err()["code"],
        "site_mismatch"
    );
    inverse["sites"][0]["address"]["mapping"]["mesh"] = json!("body");
    assert_eq!(sites(&walk, &inverse).unwrap_err()["code"], "invalid_site");
}
