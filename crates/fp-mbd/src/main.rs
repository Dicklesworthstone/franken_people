//! Print the solver model of a person, what it keeps and drops, and how far it is from the rig.
//! Exits with 1 when mass, centre of mass or inertia do not survive the conversion.
use fp_mbd::{Coordinate, Lumping, Person, Whole};
use franken_people::{Body, Error, MODEL_VERSION, POSES, Pose, Result, parse};
use serde::Serialize;
use std::{collections::BTreeMap, process::ExitCode};

const TOLERANCE: f64 = 1e-9;
const USAGE: &str = "fp-mbd \"28y man 178cm 78kg\" [left.thigh=12 ...]";

#[derive(Serialize)]
struct Placed {
    pose: &'static str,
    /// Between the centres of mass of the whole person.
    com_offset_m: f64,
    worst_offset: Lumping,
    worst_turn: Lumping,
}

#[derive(Serialize)]
struct Report<'a> {
    person: &'a str,
    supplied_kg: &'a BTreeMap<String, f64>,
    model: &'static str,
    links: usize,
    velocities: usize,
    whole: Whole,
    /// Largest difference in mass (kg), centre (m) and inertia (kg m2), in the zero pose.
    conversion_gap: [f64; 3],
    tolerance: f64,
    ok: bool,
    kept: &'a [Coordinate],
    dropped: &'a [&'static str],
    lumping: Vec<Placed>,
}

fn run() -> Result<bool> {
    let mut args = std::env::args().skip(1);
    let usage = || Error::new("usage", "Describe one person", USAGE);
    let person = args.next().ok_or_else(usage)?;
    let mut supplied = BTreeMap::new();
    for arg in args {
        let (name, kg) = arg.split_once('=').ok_or_else(usage)?;
        supplied.insert(name.to_owned(), kg.parse().map_err(|_| usage())?);
    }
    let body = Body::fit(&parse(&person)?)?;
    let solver = Person::new(&body, &body.mass_model_with(&supplied)?)?;
    let zero = body.pose(&Pose::default())?;
    let whole = solver.solver_whole(&zero)?;
    let conversion_gap = whole.gap(&solver.rig_whole(&zero)?);
    let ok = conversion_gap.iter().all(|g| *g <= TOLERANCE);
    let lumping = POSES
        .iter()
        .map(|&pose| {
            let frame = body.pose(&Pose::preset(pose)?)?;
            let all = solver.lumping(&frame)?;
            let most = |by: fn(&Lumping) -> f64| {
                all.iter()
                    .max_by(|a, b| by(a).total_cmp(&by(b)))
                    .cloned()
                    .expect("a person has links")
            };
            Ok(Placed {
                pose,
                com_offset_m: solver.solver_whole(&frame)?.gap(&solver.rig_whole(&frame)?)[1],
                worst_offset: most(|l| l.offset_m),
                worst_turn: most(|l| l.turn_rad),
            })
        })
        .collect::<Result<_>>()?;
    let report = Report {
        person: &person,
        supplied_kg: &supplied,
        model: MODEL_VERSION,
        links: solver.model.link_count(),
        velocities: solver.model.dof_count(),
        whole,
        conversion_gap,
        tolerance: TOLERANCE,
        ok,
        kept: &solver.kept,
        dropped: &solver.dropped,
        lumping,
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(Error::json)?
    );
    Ok(ok)
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{}: {}\n{}", e.code, e.message, e.hint);
            ExitCode::from(2)
        }
    }
}
