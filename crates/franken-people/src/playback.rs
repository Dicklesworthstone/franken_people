//! A clip's declared origin and the conditions of this particular playback.
//! No saved measurement or load is an input to this record.
use crate::{BASIS_SHA256, Body, Clip, Document, Error, MODEL_VERSION, Result, Sample};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "snake_case")]
enum Origin {
    #[default]
    Bare,
    Named,
    MotionDocument,
}

/// Constructed from the checked envelope or the named generator. Never
/// deserialize a report into a source. Even a matching fit is no proof
/// that another program's measurements or claims apply to these frames.
#[derive(Clone, Debug, Default, Serialize)]
pub struct MotionSource {
    kind: Origin,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    fit_id: Option<String>,
    model: Option<&'static str>,
    basis_sha256: Option<&'static str>,
    fps: Option<u32>,
    #[serde(skip)]
    original: Option<[u8; 32]>,
}

impl MotionSource {
    pub(crate) fn for_fit(&mut self, body: &Body, fps: u32) {
        self.fit_id = Some(body.person().id.clone());
        self.fps = Some(fps);
    }
}

impl Clip {
    /// Accept just the keys and controls, or a saved motion with its source.
    /// Use json_input on text first so duplicate members cannot disappear.
    pub fn decode(value: Value) -> Result<Self> {
        if value.get("schema").is_some() {
            return Document::decode(value)?.clip.ok_or_else(|| {
                Error::new(
                    "invalid_clip",
                    "The document has no timeline",
                    "Pass a saved motion or a JSON object with keys.",
                )
            });
        }
        let clip: Self = serde_json::from_value(value).map_err(Error::json)?;
        clip.validate()?;
        Ok(clip)
    }

    pub fn saved_fps(&self) -> Option<u32> {
        self.source.fps
    }

    // Includes keys, holds, seeds and notes. The in-memory source itself
    // is skipped. This detects edits after decode, never authenticates input.
    fn fingerprint(&self) -> Result<[u8; 32]> {
        Ok(Sha256::digest(serde_json::to_vec(self).map_err(Error::json)?).into())
    }

    pub(crate) fn saved(
        &mut self,
        id: String,
        model: bool,
        basis: bool,
        fps: Option<u32>,
        preset: Option<&str>,
    ) -> Result<()> {
        let original = self.fingerprint()?;
        // A file may suggest a preset name. Regenerate from the keys'
        // duration and check every control before retaining that name.
        // Never take a fit, a qualification or even the clock from a report.
        let named = if model
            && basis
            && fps.is_some()
            && let (Some(name), Some(last)) = (preset, self.keys.last())
            && let Ok(fresh) = Self::preset(name, last.time_s)
            && fresh.source.original == Some(original)
        {
            Some(name.to_owned())
        } else {
            None
        };
        self.source = MotionSource {
            kind: if named.is_some() {
                Origin::Named
            } else {
                Origin::MotionDocument
            },
            name: named,
            fit_id: Some(id),
            model: model.then_some(MODEL_VERSION),
            basis_sha256: basis.then_some(BASIS_SHA256),
            fps,
            original: Some(original),
        };
        Ok(())
    }

    pub(crate) fn generated(mut self, name: &str, fit: Option<(&Body, u32)>) -> Result<Self> {
        self.source = MotionSource {
            kind: Origin::Named,
            name: Some(name.to_owned()),
            fit_id: fit.map(|(body, _)| body.person().id.clone()),
            model: Some(MODEL_VERSION),
            basis_sha256: Some(BASIS_SHA256),
            fps: fit.map(|(_, fps)| fps),
            original: Some(self.fingerprint()?),
        };
        Ok(self)
    }

    pub(crate) fn playback(
        &self,
        body: &Body,
        fps: u32,
        samples: usize,
        duration_s: f64,
        grid: &'static str,
    ) -> Result<Playback> {
        let fit_id = &body.person().id;
        Ok(Playback {
            source: self.source.clone(),
            model: MODEL_VERSION,
            basis_sha256: BASIS_SHA256,
            fit_id: fit_id.to_owned(),
            fps,
            samples,
            duration_s,
            grid,
            retargeted: self.source.fit_id.as_ref().map(|id| id != fit_id),
            rate_changed: self.source.fps.map(|previous| previous != fps),
            clip_edited: match self.source.original {
                Some(original) => Some(self.fingerprint()? != original),
                None => None,
            },
            frame: "right-handed, +X anatomical left, -Y anterior, +Z up",
            gltf_m: "[X,Z,-Y]",
            scope: "kinematics_only",
            inherited_evidence: false,
        })
    }
}

/// The nominal frame rate is a sampling request. Keys can split a step.
/// The exported animation's time accessor is definitive.
#[derive(Clone, Debug, Serialize)]
pub struct Playback {
    pub source: MotionSource,
    pub fit_id: String,
    pub model: &'static str,
    pub basis_sha256: &'static str,
    pub fps: u32,
    pub samples: usize,
    pub duration_s: f64,
    pub grid: &'static str,
    pub retargeted: Option<bool>,
    pub rate_changed: Option<bool>,
    pub clip_edited: Option<bool>,
    pub frame: &'static str,
    pub gltf_m: &'static str,
    pub scope: &'static str,
    pub inherited_evidence: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Tick {
    take: Arc<Take>,
    index: usize,
}

#[derive(Debug)]
struct Take {
    playback: Playback,
    note: Option<String>,
    times: Vec<f64>,
}

pub(crate) fn bind(samples: &mut [Sample], playback: Playback, note: Option<String>) {
    let take = Arc::new(Take {
        playback,
        note,
        times: samples.iter().map(|s| s.time_s).collect(),
    });
    for (index, sample) in samples.iter_mut().enumerate() {
        sample.frame.tick = Some(Tick {
            take: Arc::clone(&take),
            index,
        });
    }
}

/// Add the same playback fields to a report or to asset.extras. A pose
/// made independently of Clip::sample has no source or time grid to claim.
pub fn add_playback(fields: &mut Value, samples: &[Sample]) -> Result<()> {
    crate::gltf::validate_times(samples)?;
    let fields = fields.as_object_mut().ok_or_else(|| {
        Error::new(
            "invalid_format",
            "Playback requires an object",
            "Supply a report or an asset extras object.",
        )
    })?;
    let Some(tick) = samples.iter().find_map(|s| s.frame.tick.as_ref()) else {
        if fields.contains_key("playback") || fields.contains_key("note") {
            return Err(conflict());
        }
        return Ok(());
    };
    let take = &tick.take;
    if fields
        .get("note")
        .is_some_and(|v| v.as_str() != take.note.as_deref() || !v.is_string())
    {
        return Err(conflict());
    }
    let mut playback = take.playback.clone();
    let mut intact = samples.len() == take.times.len();
    for (n, s) in samples.iter().enumerate() {
        let Some(t) = s.frame.tick.as_ref().filter(|t| Arc::ptr_eq(&t.take, take)) else {
            return Err(Error::new(
                "invalid_clip",
                "The samples mix different takes and could lose a motion limitation",
                "Sample one clip or export each take separately.",
            ));
        };
        intact &= n == t.index && s.time_s == take.times[t.index];
    }
    if !intact {
        playback.grid = "excerpt_or_retimed";
        playback.samples = samples.len();
        playback.duration_s = samples.last().expect("a sampled take").time_s;
    }
    fields.insert("playback".into(), json!(playback));
    if let Some(note) = &take.note {
        fields.insert("note".into(), json!(note));
    }
    Ok(())
}

fn conflict() -> Error {
    Error::new(
        "invalid_clip",
        "Existing motion metadata does not describe these samples",
        "Keep each take in its own report with its original note.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, MAX_NOTE_BYTES, MOTION_SCHEMA, Pose, Weights, annotate, parse};

    fn minimal() -> Value {
        json!({"keys":[{"time_s":0., "pose":{}},{"time_s":0.2,"pose":{}}],
            "note":"Simulated. No injury result."})
    }

    #[test]
    fn bytes_after_unescaping() {
        let mut value = minimal();
        for (note, valid) in [
            ("x".repeat(MAX_NOTE_BYTES), true),
            ("é".repeat(1000), true),
            ("é".repeat(1001), false),
            ("🎵".repeat(500), true),
            ("🎵".repeat(501), false),
        ] {
            value["note"] = json!(note);
            assert_eq!(Clip::decode(value.clone()).is_ok(), valid);
        }
        let mut fake = minimal();
        fake["source"] = json!({"kind":"named","name":"walk"});
        assert!(Clip::decode(fake).is_err());
    }

    #[test]
    fn a_name_is_only_a_hint_to_reconstruct_the_actual_keys() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let (wave, _) = Clip::named(&body, "wave", 2., 21, None).unwrap();
        let saved = json!({
            "schema":MOTION_SCHEMA, "request":body.person().request, "model":MODEL_VERSION,
            "basis_sha256":BASIS_SHA256, "fps":21, "clip":wave,
            "report":{"playback":{"source":{"name":"wave","fps":52},"inherited_evidence":true}}
        });
        let restored = Clip::decode(saved.clone()).unwrap();
        assert_eq!(json!(restored.source), json!(wave.source));
        assert_eq!(restored.saved_fps(), Some(21));
        let mut wrong = saved.clone();
        wrong["report"]["playback"]["source"]["name"] = json!("squat");
        let mut warning = saved;
        warning["clip"]["note"] = json!("Separate simulation");
        for edited in [wrong, warning] {
            let clip = Clip::decode(edited).unwrap();
            assert_eq!(json!(clip.source.kind), "motion_document");
            assert!(clip.source.name.is_none());
        }
    }

    #[test]
    fn raw_or_invalid_samples_cannot_take_over_an_existing_report() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let frame = body.bind_frame();
        let raw = [Sample { time_s: 0., frame }];
        let mut fields = json!({"other":42});
        assert!(add_playback(&mut fields, &[]).is_err());
        add_playback(&mut fields, &raw).unwrap();
        assert_eq!(fields, json!({"other":42}));
        let clip = Clip::decode(minimal()).unwrap();
        let (mut samples, _) = clip.sample(&body, 10).unwrap();
        samples.swap(1, 2);
        assert!(add_playback(&mut fields, &samples).is_err());
        samples.swap(1, 2);
        fields["note"] = json!("Another take");
        let saved = fields.clone();
        assert!(add_playback(&mut fields, &samples).is_err());
        assert!(add_playback(&mut fields, &raw).is_err());
        assert_eq!(saved, fields);
    }

    #[test]
    fn metadata_follows_the_sample() {
        let person = parse(EXAMPLE_ADULT).unwrap().resolve().unwrap();
        let other = Body::fit(&parse("26y woman 165cm 60kg").unwrap()).unwrap();
        let value = json!({"schema": MOTION_SCHEMA, "request": person.request,
            "clip":minimal(), "fps": 10,
            "report":{"playback":{"inherited_evidence":true},"loads":{"certified":true}}});
        let mut clip = Clip::decode(value).unwrap();
        assert_eq!(clip.saved_fps(), Some(10));
        let (mut samples, _) = clip.sample(&other, 12).unwrap();
        let mut report = json!({});
        add_playback(&mut report, &samples).unwrap();
        let p = &report["playback"];
        assert_eq!(p["source"]["kind"], "motion_document");
        assert_eq!(p["source"]["fit_id"], person.id);
        assert!(p["source"]["model"].is_null() && p["source"]["basis_sha256"].is_null());
        assert_eq!(p["fit_id"], other.person().id);
        assert_eq!(p["retargeted"], true);
        assert_eq!(p["rate_changed"], true);
        assert_eq!(p["inherited_evidence"], false);
        assert_eq!(p["clip_edited"], false);
        let bytes = other.glb(&samples, Weights::Four).unwrap();
        let size = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let head: Value = serde_json::from_slice(&bytes[20..20 + size]).unwrap();
        let extras = &head["asset"]["extras"];
        assert_eq!(extras["note"], minimal()["note"]);
        assert_eq!(extras["playback"], *p);
        assert!(extras.get("loads").is_none());
        assert!(annotate(&bytes, "A different note").is_err());

        samples[1].time_s *= 0.5;
        add_playback(&mut report, &samples).unwrap();
        assert_eq!(report["playback"]["grid"], "excerpt_or_retimed");
        add_playback(&mut report, &samples[..1]).unwrap();
        assert_eq!(report["playback"]["samples"], 1);
        assert_eq!(report["note"], minimal()["note"]);
        clip.keys[1].pose = Pose::preset("squat").unwrap();
        let (next, _) = clip.sample(&other, 10).unwrap();
        add_playback(&mut report, &next).unwrap();
        assert_eq!(report["playback"]["clip_edited"], true);
        samples[1] = next[1].clone();
        assert!(add_playback(&mut report, &samples).is_err());
        samples[1].frame = other.bind_frame();
        assert!(add_playback(&mut report, &samples).is_err());
    }
}
