//! Noninteractive command line for FrankenPeople.
#![forbid(unsafe_code)]
mod anatomy;
mod args;
mod artifact;
mod execute;
mod guide;
mod input;
mod mechanics;
mod sites;
mod store;

use args::Cli;
use asupersync::{runtime::RuntimeBuilder, types::Budget};
use clap::{CommandFactory, Parser, error::ErrorKind};
use franken_people::{Error, Result};
use serde_json::{Value, json};
use std::{
    io::{self, Write},
    process::ExitCode,
};

fn io_error(e: io::Error) -> Error {
    Error::new(
        "io",
        format!("File operation failed. {e}"),
        "Check the input path, destination directory and permissions.",
    )
}

fn write_stdout(content: &str) -> Result<()> {
    match writeln!(io::stdout().lock(), "{content}") {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(io_error(e)),
    }
}

fn playback_summary(report: &mut String, soles: &Value) {
    report
        .push_str("\nSole estimates in mm    Max shift from start    Floor height of lowest point");
    for side in ["L", "R"] {
        for (phase, label) in [("keys", "keys"), ("midpoints", "half steps")] {
            let values = &soles[side][phase];
            match (
                values["peak_displacement_m"].as_f64(),
                values["min_floor_m"].as_f64(),
                values["max_floor_m"].as_f64(),
            ) {
                (Some(shift), Some(low), Some(high)) => report.push_str(&format!(
                    "\n{side} {label:<10}            {:>12.3}            {:+.3} to {:+.3}",
                    shift * 1000.,
                    low * 1000.,
                    high * 1000.
                )),
                _ => report.push_str(&format!("\n{side} {label}    unavailable")),
            }
        }
    }
}

fn emit(verb: &str, data: Value, machine: bool, dry_run: bool) -> Result<()> {
    if machine {
        let value =
            json!({"schema":guide::WIRE,"ok":true,"command":verb,"dry_run":dry_run,"data":data});
        return write_stdout(&value.to_string());
    }
    if matches!(verb, "help" | "version")
        && let Some(text) = data.get("text").and_then(Value::as_str)
    {
        return write_stdout(text.trim_end());
    }
    if let (Some(p), Some(f)) = (data.get("person"), data.get("fit")) {
        let mut report = format!(
            "{}\nHeight {:.2} cm    Mass proxy {:.3} kg    Leg length {:.1} cm\n{} vertices    {} triangles    {} rig joints",
            p["id"].as_str().unwrap_or_default(),
            f["height_m"].as_f64().unwrap_or_default() * 100.,
            f["mass_proxy_kg"].as_f64().unwrap_or_default(),
            f["leg_length_m"].as_f64().unwrap_or_default() * 100.,
            f["vertices"],
            f["triangles"],
            f["joints"]
        );
        if let Some(m) = data.get("motion") {
            report.push_str(&format!(
                "\nKinematic motion    {} frames over {} s",
                m["samples"], m["duration_s"]
            ));
        }
        if let Some(status) = data.get("sole_hold").and_then(Value::as_str) {
            report.push_str(&format!("\nTwo-sole hold    {status}"));
        }
        if let Some(soles) = data.pointer("/artifact/sole_motion") {
            playback_summary(&mut report, soles);
            let delivered = &soles["delivery"];
            if delivered["status"] == "verified" {
                report.push_str("\nPacked playback bounds in mm");
                for side in ["L", "R"] {
                    let row = &delivered[side]["bound"];
                    if let (Some(shift), Some(low), Some(high)) = (
                        row["peak_displacement_m"].as_f64(),
                        row["min_floor_m"].as_f64(),
                        row["max_floor_m"].as_f64(),
                    ) {
                        report.push_str(&format!(
                            "\n{side}    Travel up to {:.4}    Floor {:+.4} to {:+.4}",
                            shift * 1000.,
                            low * 1000.,
                            high * 1000.
                        ));
                    }
                }
            }
        }
        if let Some(pose) = data.get("pose") {
            report.push_str(&format!("\nPose    {}", pose["angles_deg"]));
        }
        if let Some(sunk) = data.get("ground_penetration_m").and_then(Value::as_f64)
            && sunk > franken_people::CONTACT_BAND_M
        {
            report.push_str(&format!(
                "\nThis pose reaches {:.1} cm below the floor. Raise it, or bend the hips and ankles with the knees.",
                sunk * 100.
            ));
        }
        if let Some(path) = data.pointer("/artifact/path").and_then(Value::as_str) {
            report.push_str(&format!(
                "\n{} {}    {} bytes",
                if dry_run { "Would create" } else { "Created" },
                path,
                data["artifact"]["bytes"]
            ));
        }
        if data.pointer("/artifact/expression_shown") == Some(&json!(false)) {
            report.push_str(
                "\nThis file does not show the facial actions. Add --detail person to see them.",
            );
        }
        report.push_str(&format!("\nAssumptions    {}", f["warnings"]));
        return write_stdout(&report);
    }
    write_stdout(&serde_json::to_string_pretty(&data).map_err(Error::json)?)
}

fn run(machine: bool) -> Result<()> {
    let cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) => {
            let description = e.to_string();
            return match e.kind() {
                ErrorKind::DisplayHelp => emit("help", json!({"text":description}), machine, false),
                ErrorKind::DisplayVersion => emit(
                    "version",
                    json!({"text":format!("{} {}", description.trim_end(), guide::revision()),
                        "version":guide::VERSION}),
                    machine,
                    false,
                ),
                _ => Err(Error::new(
                    "usage",
                    description.trim_end(),
                    "Try people --help or people capabilities --json.",
                )),
            };
        }
    };
    if cli.action.is_none() && !machine {
        return write_stdout(&Cli::command().render_long_help().to_string());
    }
    let runtime = RuntimeBuilder::current_thread().build().map_err(|e| {
        Error::new(
            "internal",
            format!("Asupersync initialization failed. {e}"),
            "Check the runtime environment.",
        )
    })?;
    let cx = runtime.request_cx_with_budget(Budget::INFINITE.with_poll_quota(4096));
    let (verb, data) = execute::execute(&cli, &cx)?;
    if let Some(pointer) = &cli.select {
        let field = data.pointer(pointer).ok_or_else(|| {
            Error::new(
                "not_found",
                "Requested field is absent",
                "Use a JSON pointer such as /person/id and omit /data.",
            )
        })?;
        return write_stdout(&field.to_string());
    }
    emit(verb, data, machine, cli.dry_run)
}
fn main() -> ExitCode {
    franken_people::built_from(env!("FP_PROGRAM")).expect("the build script writes this text");
    let machine = std::env::args_os().skip(1).any(|x| {
        let s = x.to_string_lossy();
        matches!(
            s.as_ref(),
            "--json" | "--robot" | "--robot-triage" | "--select"
        ) || s.starts_with("--select=")
    });
    match run(machine) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let code = e.exit_code();
            let message = if machine {
                json!({"schema":guide::WIRE,"ok":false,"exit":code,"error":e}).to_string()
            } else {
                e.to_string()
            };
            let _ = writeln!(io::stderr().lock(), "{message}");
            ExitCode::from(code)
        }
    }
}
