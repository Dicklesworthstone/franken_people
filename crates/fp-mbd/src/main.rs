//! Print the solver model of a person, what it keeps and drops, and how far it is from the rig.
//! Exits with 1 when mass, centre of mass or inertia do not survive the conversion.
//! With `--motion` it runs a clip through `people loads` and through the solver instead, and
//! exits with 1 when a joint moment differs by more than 1 percent.
//! With `--fall` it lets gravity act on the person, can save the motion as a clip for
//! `people animate`, and exits with 1 when the run breaks one of its own checks.
use fp_mbd::{
    Comparison, Coordinate, Fall, Gap, Lumping, Person, Plan, SOURCES, Source, Start, Whole,
    loose_stand,
};
use franken_people::{
    Body, Carry, Clip, Error, MODEL_VERSION, POSES, Pose, Result, Side, bounded, parse,
};
use serde::Serialize;
use std::{collections::BTreeMap, io::Write, process::ExitCode};

const TOLERANCE: f64 = 1e-9;
const SECONDS: f64 = 2.5;
/// Largest difference of a joint moment, over its size.
const AGREES: f64 = 0.01;
/// A fall may not sink deeper into the ground or a limb, or gain more energy in one step.
const DEEPEST_MM: f64 = 2.;
const GAIN_J: f64 = 0.1;
/// From this height a person is dropped unless `--height` says otherwise.
const DROP_M: f64 = 0.5;
const USAGE: &str = "fp-mbd \"28y man 178cm 78kg\" [left.thigh=12 ...] \
    [--motion walk [--fps 24] [--carry left=8]] \
    [--fall drop|slump|stand [--seconds 3.5] [--height 0.5] [--step 0.001] [--clip fall.json]]";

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

#[derive(Serialize)]
struct Fallen<'a> {
    person: &'a str,
    model: &'static str,
    supplied_kg: &'a BTreeMap<String, f64>,
    height_m: f64,
    deepest_allowed_mm: f64,
    gain_allowed_j: f64,
    ok: bool,
    #[serde(flatten)]
    fall: Fall,
    /// How far the rig is from the solver in the saved clip.
    clip: Option<Gap>,
    sources: &'a [Source],
}

fn print(report: &impl Serialize) -> Result<()> {
    println!(
        "{}",
        serde_json::to_string_pretty(report).map_err(Error::json)?
    );
    Ok(())
}

fn number(arg: Option<String>) -> Result<f64> {
    arg.and_then(|n| n.parse().ok())
        .ok_or_else(|| Error::new("usage", "A number is missing", USAGE))
}

/// Writes the fall as a new clip file. An existing file stays as it is.
fn save(solver: &Person, fall: &Fall, path: &str) -> Result<Gap> {
    let (clip, gap) = solver.clip(fall)?;
    let text = serde_json::to_vec(&clip).map_err(Error::json)?;
    let failed = |e: std::io::Error| {
        Error::new(
            "io",
            format!("Cannot write {path}: {e}"),
            "Name a new file.",
        )
    };
    let mut file = std::fs::File::create_new(path).map_err(failed)?;
    file.write_all(&text).map_err(failed)?;
    Ok(gap)
}

fn run() -> Result<bool> {
    let mut args = std::env::args().skip(1);
    let usage = || Error::new("usage", "Describe one person", USAGE);
    let person = args.next().ok_or_else(usage)?;
    let mut supplied = BTreeMap::new();
    let (mut motion, mut fps, mut carried) = (None, 24, Vec::new());
    let (mut start, mut clip_file) = (None, None);
    let (mut seconds, mut height_m, mut step_s) = (3.5, None, 1e-3);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--fall" => {
                start = Some(match args.next().as_deref() {
                    Some("drop") => Start::Drop,
                    Some("slump") => Start::Slump,
                    Some("stand") => Start::Stand,
                    _ => return Err(usage()),
                });
            }
            "--clip" => clip_file = Some(args.next().ok_or_else(usage)?),
            "--seconds" => seconds = number(args.next())?,
            "--height" => height_m = Some(number(args.next())?),
            "--step" => step_s = number(args.next())?,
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
    if let Some(start) = start {
        if motion.is_some() || !carried.is_empty() {
            return Err(usage());
        }
        let height_m = height_m.unwrap_or(if start == Start::Drop { DROP_M } else { 0. });
        let plan = Plan {
            start,
            seconds: bounded("seconds", seconds, 0.05, 20.)?,
            step_s: bounded("step", step_s, 1e-5, 2e-3)?,
            height_m: bounded("height", height_m, 0., 10.)?,
            fps,
        };
        bounded("fps", f64::from(fps), 1., 240.)?;
        let fall = solver.fall(&loose_stand()?, plan)?;
        let clip = match clip_file {
            Some(path) => Some(save(&solver, &fall, &path)?),
            None => None,
        };
        let report = Fallen {
            person: &person,
            model: MODEL_VERSION,
            supplied_kg: &supplied,
            height_m,
            deepest_allowed_mm: DEEPEST_MM,
            gain_allowed_j: GAIN_J,
            ok: fall.deepest_mm.max(fall.deepest_overlap_mm) <= DEEPEST_MM
                && fall.worst_gain_j <= GAIN_J
                && fall.joints.iter().all(|j| j.most <= 1.),
            fall,
            clip,
            sources: &SOURCES,
        };
        print(&report)?;
        return Ok(report.ok);
    }
    if clip_file.is_some() || height_m.is_some() {
        return Err(usage());
    }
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
