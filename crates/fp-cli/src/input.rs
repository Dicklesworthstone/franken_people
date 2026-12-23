use crate::{
    args::{Example, Posture, Subject},
    io_error,
};
use franken_people::*;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

fn source_error() -> Error {
    Error::new(
        "subject_required",
        "Choose exactly one source of measurements",
        "Quote a description, use --example adult, pass --input FILE, or provide --sex male --age 34 --height 180cm --weight 84kg.",
    )
}
pub(crate) fn read<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let stream: Box<dyn Read> = if path == Path::new("-") {
        Box::new(io::stdin().lock())
    } else {
        let file = File::open(path).map_err(io_error)?;
        if !file.metadata().map_err(io_error)?.is_file() {
            return Err(Error::new(
                "invalid_path",
                "Expected a regular file",
                "Use --input - for a pipe.",
            ));
        }
        Box::new(file)
    };
    let mut input = Vec::new();
    stream
        .take(MAX_INPUT_BYTES as u64 + 1)
        .read_to_end(&mut input)
        .map_err(io_error)?;
    if input.len() > MAX_INPUT_BYTES {
        return Err(Error::new(
            "too_large",
            "The input is larger than one MiB",
            "Use a compact JSON request or a shorter clip.",
        ));
    }
    serde_json::from_slice(&input).map_err(Error::json)
}

pub(crate) fn timeline(path: &Path) -> Result<(Clip, Option<u32>)> {
    let input: Value = read(path)?;
    if input.get("schema").is_some() {
        let doc = Document::decode(input)?;
        let clip = doc.clip.ok_or_else(|| {
            Error::new(
                "invalid_clip",
                "The document has no timeline",
                "Pass a saved motion or a JSON object with keys.",
            )
        })?;
        return Ok((clip, doc.fps));
    }
    Ok((serde_json::from_value(input).map_err(Error::json)?, None))
}

impl Subject {
    pub(crate) fn supplied(&self) -> bool {
        self.description.is_some()
            || self.describe.is_some()
            || self.input.is_some()
            || self.example.is_some()
            || self.age.is_some()
            || self.sex.is_some()
            || self.height.is_some()
            || self.weight.is_some()
            || self.body_fat.is_some()
            || self.legs.is_some()
            || self.muscularity.is_some()
    }
    pub(crate) fn source(&self) -> Result<(Document, Option<Units>)> {
        let flags = self.age.is_some()
            || self.sex.is_some()
            || self.height.is_some()
            || self.weight.is_some()
            || self.body_fat.is_some()
            || self.legs.is_some()
            || self.muscularity.is_some();
        if [
            self.description.is_some(),
            self.describe.is_some(),
            self.example.is_some(),
            self.input.is_some(),
            flags,
        ]
        .into_iter()
        .filter(|v| *v)
        .count()
            != 1
        {
            return Err(source_error());
        }
        let (request, units) = if let Some(path) = &self.input {
            return Ok((Document::decode(read(path)?)?, None));
        } else if let Some(description) = self.description.as_ref().or(self.describe.as_ref()) {
            parse_with_units(description)?
        } else if let Some(example) = self.example {
            parse_with_units(match example {
                Example::Adult | Example::Man => EXAMPLE_ADULT,
                Example::Muscular => EXAMPLE_MUSCULAR,
                Example::Child | Example::Girl => EXAMPLE_CHILD,
                Example::Woman => "26y woman 165cm 60kg",
                Example::Boy => "8y boy 128cm 26kg",
            })?
        } else {
            let sex = self.sex.as_deref().ok_or_else(source_error)?;
            let age = self.age.ok_or_else(source_error)?;
            let weight = self.weight.as_deref().ok_or_else(source_error)?;
            let h = match self.height.as_deref() {
                Some("normal" | "average" | "median" | "typical") => "normal height",
                Some(v) => v,
                None => "",
            };
            if weight.len() > 32 || h.len() > 32 {
                return Err(source_error());
            }
            let (mut r, units) = measurements(age, sex, h, weight)?;
            r.legs = match self.legs.as_deref() {
                None | Some("average") => Legs::Average,
                Some("long") => Legs::Long,
                Some("short") => Legs::Short,
                _ => {
                    return Err(Error::new(
                        "invalid_legs",
                        "Unrecognized leg length",
                        "Use short, average or long.",
                    ));
                }
            };
            r.body_fat_percent = self.body_fat;
            r.muscularity = self.muscularity;
            (r, units)
        };
        Ok((Document::new(request.resolve()?.request), Some(units)))
    }
    pub(crate) fn document(&self) -> Result<Document> {
        Ok(self.source()?.0)
    }
    pub(crate) fn request(&self) -> Result<Request> {
        Ok(self.document()?.request)
    }
    pub(crate) fn body(&self) -> Result<Body> {
        self.document()?.body()
    }
    pub(crate) fn posed(&self, posture: &Posture) -> Result<(Body, Pose)> {
        let d = self.document()?;
        Ok((d.body()?, posture.evaluate(&d)?))
    }
}

impl Posture {
    /// Whether the command line says anything about a pose.
    pub(crate) fn given(&self) -> bool {
        self.preset.is_some()
            || self.pose_file.is_some()
            || !self.edits.is_empty()
            || !self.pinch.is_empty()
            || !self.express.is_empty()
    }

    pub(crate) fn pinches(&self) -> Result<Vec<(Side, Pinch)>> {
        let mut out: Vec<(Side, Pinch)> = Vec::new();
        for text in &self.pinch {
            let parts = text.split_once('=').and_then(|(hand, finger)| {
                let side = match hand.trim() {
                    "left" => Side::Left,
                    "right" => Side::Right,
                    _ => return None,
                };
                let finger = Value::from(finger.trim());
                Some((side, serde_json::from_value(finger).ok()?))
            });
            match parts {
                Some(p) if out.iter().all(|o| o.0 != p.0) => out.push(p),
                _ => {
                    return Err(Error::new(
                        "usage",
                        format!("Cannot pinch with {text:?}"),
                        "Use --pinch right=index once for each hand. Fingers are index, middle, ring, little and key.",
                    ));
                }
            }
        }
        Ok(out)
    }

    pub(crate) fn evaluate(&self, doc: &Document) -> Result<Pose> {
        let mut p = match self.pose_file.as_deref() {
            Some(path) => {
                let value: Value = read(path)?;
                if value.get("schema").is_some() {
                    Document::decode(value)?.pose.ok_or_else(|| {
                        Error::new(
                            "invalid_pose",
                            "Document does not include a pose",
                            "Use --pose-file with a saved pose or a raw Pose.",
                        )
                    })?
                } else {
                    serde_json::from_value(value).map_err(Error::json)?
                }
            }
            None => match &self.preset {
                Some(name) => Pose::preset(name)?,
                None => doc.initial_pose()?,
            },
        };
        for edit in &self.edits {
            p.edit(edit)?;
        }
        for action in &self.express {
            p.express(action)?;
        }
        p.validate()?;
        let pinches = self.pinches()?;
        if !pinches.is_empty() {
            // Where the pads meet depends on the hand, so this needs the fitted body.
            let body = doc.body()?;
            for (side, pinch) in pinches {
                p = body.pinch(&p, side, pinch)?;
            }
        }
        Ok(p)
    }
}
