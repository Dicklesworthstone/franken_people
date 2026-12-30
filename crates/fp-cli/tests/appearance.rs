//! An adult's nipples, areolae, genitals and pubic hair show unless the call hides them, and a saved
//! subject keeps that choice.
use serde_json::Value;
use std::{path::Path, process::Command};

fn people(folder: &Path, args: &[&str]) -> Value {
    let run = Command::new(env!("CARGO_BIN_EXE_people"))
        .args(args)
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    serde_json::from_slice::<Value>(&run.stdout).unwrap()["data"].take()
}

#[test]
fn hidden_adult_surfaces_are_recorded_and_kept_by_a_saved_subject() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    let shown = people(folder, &["create", "--example", "woman", "--json"]);
    assert_eq!(shown["appearance"].get("adult"), None, "{shown}");
    let hide = "create --example woman --adult hidden -o woman.json --json";
    let hidden = people(folder, &hide.split(' ').collect::<Vec<_>>());
    assert_eq!(hidden["appearance"]["adult"], "hidden");
    let again = people(folder, &["create", "-i", "woman.json", "--json"]);
    assert_eq!(again["appearance"]["adult"], "hidden");
    let shown = people(
        folder,
        &["create", "-i", "woman.json", "--adult", "shown", "--json"],
    );
    assert_eq!(shown["appearance"].get("adult"), None, "{shown}");
}
