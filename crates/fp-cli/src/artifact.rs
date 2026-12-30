use crate::{
    args::{Detail, Export},
    io_error,
};
use asupersync::Cx;
use franken_people::*;
use serde_json::{Value, json};
use std::{
    io::{self, Write},
    path::Path,
};

pub(crate) fn checkpoint(cx: &Cx) -> Result<()> {
    cx.checkpoint().map_err(|_| {
        Error::new(
            "cancelled",
            "The request was cancelled before publication",
            "Retry in a new request context.",
        )
    })
}

fn collision() -> Error {
    Error::new(
        "already_exists",
        "The output path already exists",
        "Choose a new --out path. Existing files are never replaced.",
    )
}
pub(crate) fn destination(path: &Path) -> Result<&Path> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !parent.is_dir() {
        return Err(Error::new(
            "invalid_path",
            "Missing output directory",
            "Select an existing directory.",
        ));
    }
    match path.symlink_metadata() {
        Ok(_) => Err(collision()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(parent),
        Err(e) => Err(io_error(e)),
    }
}

pub(crate) fn publish(cx: &Cx, path: &Path, bytes: &[u8], dry_run: bool) -> Result<Value> {
    let parent = destination(path)?;
    checkpoint(cx)?;
    let sha = digest(bytes);
    if !dry_run {
        let mut stage = tempfile::NamedTempFile::new_in(parent).map_err(io_error)?;
        stage.write_all(bytes).map_err(io_error)?;
        stage.as_file().sync_all().map_err(io_error)?;
        checkpoint(cx)?;
        stage.persist_noclobber(path).map_err(|e| {
            if e.error.kind() == io::ErrorKind::AlreadyExists {
                collision()
            } else {
                io_error(e.error)
            }
        })?;
    }
    Ok(json!({"path":path,"bytes":bytes.len(),"sha256":sha,"published":!dry_run}))
}

pub(crate) fn output(
    cx: &Cx,
    x: &Export,
    body: &Body,
    samples: &[Sample],
    document: Value,
    dry: bool,
) -> Result<Value> {
    motion_output(cx, x, body, samples, document, dry, false)
}

pub(crate) fn motion_output(
    cx: &Cx,
    x: &Export,
    body: &Body,
    samples: &[Sample],
    document: Value,
    dry: bool,
    verify_sole_hold: bool,
) -> Result<Value> {
    let whole = x.detail == Some(Detail::Person);
    if verify_sole_hold
        && (whole
            || !x
                .out
                .as_deref()
                .and_then(Path::extension)
                .is_some_and(|s| s.eq_ignore_ascii_case("glb")))
    {
        return Err(Error::new(
            "invalid_format",
            "Sole verification requires a surface GLB",
            "Use --detail surface -o motion.glb or remove --verify-sole-hold.",
        ));
    }
    if whole && x.full_weights {
        return Err(Error::new(
            "invalid_format",
            "A detailed person carries four skin influences",
            "Omit --full-weights, or use --detail surface.",
        ));
    }
    let Some(path) = x.out.as_deref() else {
        if x.full_weights || whole {
            return Err(Error::new(
                "invalid_format",
                "Full weights and a detailed person require a GLB output",
                "Use --out model.glb.",
            ));
        }
        return Ok(Value::Null);
    };
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    if (x.full_weights || whole) && ext != "glb" {
        return Err(Error::new(
            "invalid_format",
            "Full weights and a detailed person require a GLB output",
            "Use --out model.glb.",
        ));
    }
    let weights = if x.full_weights {
        Weights::All
    } else {
        Weights::Four
    };
    checkpoint(cx)?;
    let (bytes, sole_motion) = match ext.as_str() {
        "glb" if whole => (body.person_glb(samples)?, None),
        "glb" if verify_sole_hold => {
            body.glb_with_verified_soles(samples, weights, || checkpoint(cx))?
        }
        "glb" => body.glb_with_sole_motion(samples, weights)?,
        "obj" if samples.len() == 1 => (body.obj(&samples[0].frame)?.into_bytes(), None),
        "json" => (
            serde_json::to_vec_pretty(&document).map_err(Error::json)?,
            None,
        ),
        _ => {
            return Err(Error::new(
                "invalid_format",
                "Unsupported output extension for this operation",
                "Use .glb for a rig or clip, .json for data, or .obj for a static pose.",
            ));
        }
    };
    let mut artifact = publish(cx, path, &bytes, dry)?;
    if let Some(report) = sole_motion {
        artifact["sole_motion"] = report;
    }
    if !whole && ext != "json" && samples.iter().any(|s| s.frame.expressive()) {
        artifact["expression_shown"] = json!(false);
    }
    Ok(artifact)
}
