//! The program never replaces a file, and says so before it starts to work.
use serde_json::Value;
use std::{path::Path, process::Command};

fn refusal(folder: &Path, args: &[&str]) -> (Option<i32>, String) {
    let run = Command::new(env!("CARGO_BIN_EXE_people"))
        .args(args)
        .current_dir(folder)
        .output()
        .unwrap();
    let said: Value = serde_json::from_slice(&run.stderr).unwrap();
    let code = said["error"]["code"].as_str().unwrap().to_owned();
    (run.status.code(), code)
}

#[test]
fn an_output_that_cannot_be_written_is_refused_before_any_work() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    std::fs::write(folder.join("old.glb"), "kept").unwrap();
    for verb in ["create", "portrait", "animate", "reach", "pose", "anatomy"] {
        // Nobody can be fitted to this height, so a later check would complain about the person instead.
        let call = |out| refusal(folder, &[verb, "--json", "30y man 9cm 80kg", "-o", out]);
        assert_eq!(
            call("old.glb"),
            (Some(5), "already_exists".into()),
            "{verb}"
        );
        assert_eq!(call("none/new.glb").1, "invalid_path", "{verb}");
        let person = call("new.glb").1;
        assert!(
            !["already_exists", "invalid_path"].contains(&&*person),
            "{verb}: {person}"
        );
    }
    assert_eq!(std::fs::read(folder.join("old.glb")).unwrap(), b"kept");
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), 1);
}
