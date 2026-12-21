//! Drives the built `people` binary through scripts/accept.py, one process per call.
use std::{path::Path, process::Command};

#[test]
#[ignore = "needs Python 3 and about a minute. Run with --release -- --ignored"]
fn the_binary_passes_its_acceptance_script() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let run = Command::new("python3")
        .arg(root.join("scripts/accept.py"))
        .arg(env!("CARGO_BIN_EXE_people"))
        .arg("--output")
        .arg(env!("CARGO_TARGET_TMPDIR"))
        .output()
        .expect("python3 starts");
    let text = String::from_utf8_lossy(&run.stdout);
    let tail: Vec<&str> = text.lines().rev().take(12).collect();
    println!(
        "{}",
        tail.iter().rev().copied().collect::<Vec<_>>().join("\n")
    );
    assert!(
        run.status.success(),
        "{}\n{}",
        tail.iter().rev().copied().collect::<Vec<_>>().join("\n"),
        String::from_utf8_lossy(&run.stderr)
    );
}
