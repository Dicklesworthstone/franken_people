//! Holds the README's table of what the body has and lacks against the built program.
use serde_json::Value;
use std::process::Command;

const README: &str = include_str!("../../../README.md");
const TITLE: &str = "### What the body has and lacks\n";

/// Run `people` in an empty folder. The answer is its JSON data or its error.
fn people(args: &[&str]) -> Result<Value, Value> {
    let folder = tempfile::tempdir().unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_people"))
        .args(args)
        .current_dir(&folder)
        .output()
        .unwrap();
    let json = |bytes: &[u8]| serde_json::from_slice::<Value>(bytes).unwrap();
    if run.status.success() {
        Ok(json(&run.stdout)["data"].take())
    } else {
        Err(json(&run.stderr)["error"].take())
    }
}

/// Cells of the row with this title.
fn row(title: &str) -> Vec<&'static str> {
    let start = format!("| {title} |");
    let table = README.split(TITLE).nth(1).expect("the table has a title");
    let table = table.split("\n#").next().unwrap();
    let mut rows = table.lines().filter(|line| line.starts_with(&start));
    let line = rows.next().unwrap_or_else(|| panic!("no row {title}"));
    assert!(rows.next().is_none(), "two rows {title}");
    let cells: Vec<_> = line.trim_matches('|').split('|').map(str::trim).collect();
    assert_eq!(cells.len(), 5, "{title}");
    cells
}

/// The whole number in front of some words.
fn count(cell: &str, words: &str) -> u64 {
    let before = cell
        .split(words)
        .next()
        .filter(|before| before.len() < cell.len())
        .unwrap_or_else(|| panic!("no {words:?} in {cell:?}"));
    let digits = before.rsplit(|c: char| !c.is_ascii_digit()).next();
    digits.unwrap().parse().unwrap()
}

fn length(list: &Value) -> u64 {
    list.as_array().unwrap().len() as u64
}

#[test]
fn the_counts_in_the_readme_match_the_program() {
    let layers = people(&["anatomy", "--json"]).unwrap()["source"]["layers"].take();
    let anatomy = row("Anatomy");
    for (cell, words, layer) in [
        (1, " of an adult's 206 bones", "bone"),
        (1, " discs", "disc"),
        (1, " cartilages", "cartilage"),
        (2, " muscles", "muscle"),
        (2, " tendons", "tendon"),
        (2, " ligaments", "ligament"),
    ] {
        assert_eq!(
            Some(count(anatomy[cell], words)),
            layers[layer].as_u64(),
            "{layer}"
        );
    }
    assert_eq!(layers.as_object().unwrap().len(), 6, "a layer has no count");
    let present = count(anatomy[1], " of an adult's 206 bones");
    assert_eq!(present + count(anatomy[3], " bones: "), 206);
    let parts = [
        " of the skull",
        " collarbones",
        " shoulder blades",
        " of the arms",
    ];
    let missing: u64 = parts.iter().map(|part| count(anatomy[3], part)).sum();
    assert_eq!(present + missing, 206);

    let here = row("Movement")[1];
    let offer = people(&["capabilities", "--json"]).unwrap();
    let rig = people(&["joints", "--example", "adult", "--json"]).unwrap();
    let limits = people(&["limits", "--json"]).unwrap();
    let controls = limits.get("controls").unwrap_or(&limits);
    assert_eq!(count(here, " joints"), length(&rig["landmarks"]));
    assert_eq!(count(here, " controls"), length(controls));
    assert_eq!(count(here, " poses"), length(&offer["poses"]));
    assert_eq!(count(here, " motions"), length(&offer["motions"]));

    let mass = people(&["mass", "--example", "adult", "--json"]).unwrap();
    let segments = count(row("Mechanics")[1], " segments");
    assert_eq!(segments, length(&mass["mass"]["segments"]));
}

#[test]
fn what_the_readme_calls_missing_is_not_in_the_catalog() {
    for part in [
        "skull",
        "mandible",
        "clavicle",
        "scapula",
        "humerus",
        "radius",
        "ulna",
        "carpal",
        "biceps brachii",
        "deltoid",
        "heart",
    ] {
        let error = people(&["anatomy", "--search", part, "--json"]).unwrap_err();
        assert_eq!(error["code"], "not_found", "{part}");
    }
    assert!(people(&["anatomy", "--search", "femur", "--json"]).is_ok());
}

#[test]
fn every_command_in_the_table_runs() {
    for title in ["Appearance", "Anatomy", "Movement", "Mechanics"] {
        let command = row(title)[4].trim_matches('`');
        let args: Vec<_> = command.split(' ').collect();
        assert_eq!(args[0], "people", "{command}");
        people(&args[1..]).unwrap_or_else(|error| panic!("{command}: {error}"));
    }
}
