// Finds out which sources a program is built from. `people version` prints it and every export
// carries it. No clock is read, so two builds of one commit stay identical.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

/// What goes into the program, seen from the root of the workspace.
const OWN: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "assets",
    "crates/fp-core",
    "crates/franken-people",
    "crates/fp-cli",
    "crates/fp-wasm",
];

/// Crates of other projects that are compiled from the folders beside this one.
const BESIDE: &[(&str, &[&str])] = &[
    ("franken_threed", &["crates/f3d-core", "crates/f3d-math"]),
    ("frankensim", &["crates/fs-biomech"]),
];

fn git(at: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new("git");
    // A hook hands down the places of its own repository.
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        command.env_remove(name);
    }
    let out = command
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(at)
        .args(args)
        .output()
        .ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    out.status.success().then(|| text.trim_end().to_owned())
}

fn watch(path: &Path) {
    // Cargo runs this script every time if a watched path is missing.
    if path.exists() {
        println!("cargo::rerun-if-changed={}", path.display());
    }
}

/// Commit of a project and whether these paths in it differ from that commit, as JSON fields.
fn source(root: &Path, paths: &[&str]) -> String {
    for path in paths {
        watch(&root.join(path));
    }
    known(root, paths).unwrap_or_else(|| r#""revision":"unknown","changed":null"#.into())
}

fn known(root: &Path, paths: &[&str]) -> Option<String> {
    // An unpacked archive can lie inside another repository, which says nothing about it.
    let top = PathBuf::from(git(root, &["rev-parse", "--show-toplevel"])?);
    if fs::canonicalize(top).ok()? != fs::canonicalize(root).ok()? {
        return None;
    }
    let revision = git(root, &["rev-parse", "--verify", "HEAD"])?;
    if revision.len() < 40 || !revision.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    // Every commit and checkout adds a line to the log of HEAD.
    for name in ["HEAD", "logs/HEAD"] {
        watch(&root.join(git(root, &["rev-parse", "--git-path", name])?));
    }
    let mut status = vec!["status", "--porcelain", "--untracked-files=normal", "--"];
    status.extend(paths);
    let changed = !git(root, &status)?.is_empty();
    Some(format!(r#""revision":"{revision}","changed":{changed}"#))
}

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let beside = BESIDE.iter().map(|(name, paths)| {
        let fields = source(&root.join("..").join(name), paths);
        format!(r#""{name}":{{{fields}}}"#)
    });
    println!(
        r#"cargo::rustc-env=FP_PROGRAM={{"version":"{}","target":"{}",{},"beside":{{{}}}}}"#,
        env::var("CARGO_PKG_VERSION").unwrap(),
        env::var("TARGET").unwrap(),
        source(&root, OWN),
        beside.collect::<Vec<_>>().join(",")
    );
}
