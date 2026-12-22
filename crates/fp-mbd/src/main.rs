//! Print the solver model of a person, what it keeps and drops, and how far it is from the rig.
//! Exits with 1 when mass, centre of mass or inertia do not survive the conversion.
//! With `--motion` it runs a clip through `people loads` and through the solver instead, and
//! exits with 1 when a joint moment differs by more than 1 percent.
use fp_mbd::{Comparison, Coordinate, Lumping, Person, Whole};
use franken_people::{
    Body, Carry, Clip, Error, MODEL_VERSION, POSES, Pose, Result, Side, bounded, parse,
};
use serde::Serialize;
use std::{collections::BTreeMap, process::ExitCode};

const TOLERANCE: f64 = 1e-9;
const SECONDS: f64 = 2.5;
/// Largest difference of a joint moment, over its size.
const AGREES: f64 = 0.01;
const USAGE: &str =
    "fp-mbd \"28y man 178cm 78kg\" [left.thigh=12 ...] [--motion walk [--fps 24] [--carry left=8]]";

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

#[derive(Serialize)]
struct Loads<'a> {
    person: &'a str,
    model: &'static str,
    motion: &'a str,
    seconds: f64,
    fps: u32,
    carried: &'a [Carry],
    /// Largest difference between `loads` and the solver on the same motion, over the moment.
    worst_gap: f64,
    /// The same for the plain model with fifteen links.
    worst_plain_gap: f64,
    tolerance: f64,
    ok: bool,
    #[serde(flatten)]
    all: Comparison,
}

fn print(report: &impl Serialize) -> Result<()> {
    println!(
        "{}",
        serde_json::to_string_pretty(report).map_err(Error::json)?
    );
    Ok(())
}

fn run() -> Result<bool> {
    let mut args = std::env::args().skip(1);
    let usage = || Error::new("usage", "Describe one person", USAGE);
    let person = args.next().ok_or_else(usage)?;
    let mut supplied = BTreeMap::new();
    let (mut motion, mut fps, mut carried) = (None, 24, Vec::new());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--motion" => motion = Some(args.next().ok_or_else(usage)?),
            "--fps" => fps = args.next().and_then(|n| n.parse().ok()).ok_or_else(usage)?,
            "--carry" => {
                let arg = args.next().ok_or_else(usage)?;
                let (side, mass_kg) = match arg.split_once('=') {
                    Some(("left", kg)) => (Side::Left, kg),
                    Some(("right", kg)) => (Side::Right, kg),
                    _ => return Err(usage()),
                };
                let mass_kg = mass_kg.parse().map_err(|_| usage())?;
                carried.push(Carry { side, mass_kg });
            }
            _ => {
                let (name, kg) = arg.split_once('=').ok_or_else(usage)?;
                supplied.insert(name.to_owned(), kg.parse().map_err(|_| usage())?);
            }
        }
    }
    let body = Body::fit(&parse(&person)?)?;
    let mut solver = Person::new(&body, &body.mass_model_with(&supplied)?)?;
    if let Some(motion) = motion {
        // `loads` uses the usual masses of the body.
        if !supplied.is_empty() {
            return Err(usage());
        }
        bounded("fps", f64::from(fps), 1., 240.)?;
        let (clip, _) = Clip::named(&body, &motion, SECONDS, fps, None)?;
        solver.carry(&carried)?;
        let (_, all) = solver.compare(&clip, fps, &carried)?;
        let worst = |of: fn(&fp_mbd::Moment) -> f64| all.moments.iter().map(of).fold(0., f64::max);
        let worst_gap = worst(|m| m.gap(m.solver_nm));
        let report = Loads {
            person: &person,
            model: MODEL_VERSION,
            motion: &motion,
            seconds: SECONDS,
            fps,
            carried: &carried,
            worst_gap,
            worst_plain_gap: worst(|m| m.gap(m.plain_nm)),
            tolerance: AGREES,
            ok: worst_gap <= AGREES,
            all,
        };
        print(&report)?;
        return Ok(report.ok);
    }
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
    print(&report)?;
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
