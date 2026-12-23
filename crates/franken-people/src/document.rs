//! Local handoff between the CLI, Wasm and native callers. A saved fit is
//! regenerated from measurements. External coordinates and IDs are not trusted.
use crate::{Appearance, BASIS_SHA256, Body, Clip, Error, MODEL_VERSION, Pose, Request, Result};
use serde::Deserialize;
use serde_json::Value;

pub const SUBJECT_SCHEMA: &str = "frankenpeople.subject/1";
pub const MOTION_SCHEMA: &str = "frankenpeople.motion/1";
pub const CLI_SCHEMA: &str = "frankenpeople.cli/1";

#[derive(Clone, Debug)]
pub struct Document {
    pub request: Request,
    pub pose: Option<Pose>,
    pub appearance: Appearance,
    pub clip: Option<Clip>,
    pub fps: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    #[serde(rename = "request")]
    _request: serde::de::IgnoredAny,
    schema: String,
    #[serde(default)]
    appearance: Appearance,
    pose: Option<Pose>,
    clip: Option<Clip>,
    fps: Option<u32>,
    // evidence() checks every pin before optional fields can turn null
    // into an absent value.
    #[serde(rename = "id")]
    _id: Option<String>,
    model: Option<String>,
    basis_sha256: Option<String>,
    #[serde(rename = "report")]
    _report: Option<serde::de::IgnoredAny>,
}

fn invalid() -> Error {
    Error::new(
        "invalid_request",
        "Expected SI measurements, a supported subject or motion document, or a successful CLI result",
        "Use people schema --select '' or pipe people parse --json into --input -.",
    )
}
fn field_error(code: &str, path: &str) -> Error {
    Error::new(
        code,
        format!("Missing, mistyped or conflicting evidence at {path}"),
        "Use the unedited result from a matching build or pass just the intended SI request to refit.",
    )
}

fn measurements(value: &Value, path: &str) -> Result<crate::Person> {
    let request: Request =
        serde_json::from_value(value.clone()).map_err(|_| field_error("invalid_request", path))?;
    request.resolve().map_err(|mut error| {
        error.message = format!("{path} — {}", error.message);
        error
    })
}

/// Verify every supplied representation against one resolved request. Only
/// descend through subject evidence, never into arbitrary pose or joint data.
fn evidence(value: &Value, path: &str, person: &crate::Person) -> Result<()> {
    if !value.is_object() {
        return Err(field_error("invalid_request", path));
    }
    if let Some(other) = value.get("request") {
        let field = format!("{path}/request");
        if measurements(other, &field)?.id != person.id {
            return Err(field_error("identity_mismatch", &field));
        }
    }
    for (key, expected, code) in [
        ("id", person.id.as_str(), "identity_mismatch"),
        ("model", MODEL_VERSION, "model_mismatch"),
        ("basis_sha256", BASIS_SHA256, "model_mismatch"),
    ] {
        if let Some(pin) = value.get(key)
            && pin.as_str() != Some(expected)
        {
            return Err(field_error(code, &format!("{path}/{key}")));
        }
    }
    for key in ["person", "fit", "report"] {
        if let Some(child) = value.get(key) {
            evidence(child, &format!("{path}/{key}"), person)?;
        }
    }
    Ok(())
}

impl Document {
    pub fn new(request: Request) -> Self {
        Self {
            request,
            pose: None,
            clip: None,
            fps: None,
            appearance: Appearance::default(),
        }
    }
    pub fn body(&self) -> Result<Body> {
        Ok(Body::fit(&self.request)?.with_appearance(self.appearance))
    }
    pub fn initial_pose(&self) -> Result<Pose> {
        self.pose
            .clone()
            .or_else(|| self.clip.as_ref()?.keys.first().map(|k| k.pose.clone()))
            .map_or_else(|| Pose::preset("stand"), Ok)
    }
    /// Decode the original bytes, checking length and duplicate object keys
    /// at every level before constructing a map.
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        Self::decode(crate::json_input(bytes)?)
    }

    /// Decode a materialized value. Duplicate keys cannot be detected after
    /// conversion to a map. Use [Self::from_json] for text and byte streams.
    pub fn decode(value: Value) -> Result<Self> {
        let d = match value.get("schema") {
            None => {
                let request: Request = serde_json::from_value(value).map_err(Error::json)?;
                Self::new(request.resolve()?.request)
            }
            Some(schema) if matches!(schema.as_str(), Some(SUBJECT_SCHEMA | MOTION_SCHEMA)) => {
                let person = measurements(&value["request"], "/request")?;
                evidence(&value, "", &person)?;
                let preset = value
                    .pointer("/report/playback/source/name")
                    .and_then(Value::as_str)
                    .filter(|name| crate::CLIPS.contains(name))
                    .map(str::to_owned);
                let mut r: Record = serde_json::from_value(value).map_err(Error::json)?;
                if r.schema == SUBJECT_SCHEMA && (r.clip.is_some() || r.fps.is_some())
                    || r.schema == MOTION_SCHEMA && (r.pose.is_some() || r.clip.is_none())
                {
                    return Err(invalid());
                }
                if let Some(clip) = &mut r.clip {
                    clip.saved(
                        person.id,
                        r.model.is_some(),
                        r.basis_sha256.is_some(),
                        r.fps,
                        preset.as_deref(),
                    )?;
                }
                Self {
                    request: person.request,
                    appearance: r.appearance,
                    clip: r.clip,
                    pose: r.pose,
                    fps: r.fps,
                }
            }
            Some(schema) if schema == CLI_SCHEMA && value["ok"] == true => {
                let data = &value["data"];
                let path = if data.get("request").is_some() {
                    "/data/request"
                } else {
                    "/data/person/request"
                };
                let r = value
                    .pointer(path)
                    .ok_or_else(|| field_error("invalid_request", path))?;
                let person = measurements(r, path)?;
                evidence(&value, "", &person)?;
                evidence(data, "/data", &person)?;
                let mut doc = Self::new(person.request);
                if let Some(p) = data.get("pose") {
                    doc.pose = Some(serde_json::from_value(p.clone()).map_err(Error::json)?);
                }
                if let Some(a) = data.get("appearance") {
                    doc.appearance = serde_json::from_value(a.clone()).map_err(Error::json)?;
                }
                doc
            }
            _ => return Err(invalid()),
        };
        if let Some(ref p) = d.pose {
            p.validate()?;
        }
        if let Some(ref c) = d.clip {
            c.validate()?;
        }
        if let Some(fps) = d.fps {
            crate::bounded("fps", f64::from(fps), 1., 240.)?;
        }
        Ok(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_CHILD, parse};
    use serde_json::json;
    #[test]
    fn untrusted_envelopes() {
        let request = parse(EXAMPLE_CHILD).unwrap();
        let squat = Pose::preset("squat").unwrap();
        let mut value = json!({"request":request,"schema":SUBJECT_SCHEMA,"basis_sha256":BASIS_SHA256,"pose":squat});
        let read = Document::decode(value.clone()).unwrap();
        assert_eq!(
            read.initial_pose().unwrap().angle("left.knee"),
            squat.angle("left.knee")
        );
        value["basis_sha256"] = json!("unexpected");
        assert_eq!(Document::decode(value).unwrap_err().code, "model_mismatch");
        assert!(
            Document::decode(json!({"schema":CLI_SCHEMA,"ok":false,"data":{"request":request}}))
                .is_err()
        );
        assert!(
            Document::decode(
                json!({"schema":CLI_SCHEMA,"ok":true,"data":{"id":"x","request":request}})
            )
            .is_err()
        );
        assert!(Document::decode(json!({"schema":MOTION_SCHEMA,"request":request})).is_err());
    }

    #[test]
    fn all_envelope_evidence_must_agree() {
        let person = parse(EXAMPLE_CHILD).unwrap().resolve().unwrap();
        let good = json!({
            "schema":CLI_SCHEMA,"ok":true,
            "data":{"request":person.request,"id":person.id,"person":person,
                "fit":{"model":MODEL_VERSION,"basis_sha256":BASIS_SHA256}}
        });
        assert_eq!(
            Document::decode(good.clone()).unwrap().request,
            person.request
        );
        let mut same = good.clone();
        same["data"]["person"]["request"]["build"]["arms"] = json!(-0.);
        Document::decode(same).unwrap();
        for (path, value) in [
            ("/data/fit/basis_sha256", json!(32)),
            ("/data/fit/model", Value::Null),
            ("/data/fit", json!([])),
            ("/data/id", json!(false)),
            ("/data/person/id", json!("other")),
            ("/data/person/request", json!({"age_years":2})),
            (
                "/data/person/request",
                json!(parse(crate::EXAMPLE_ADULT).unwrap()),
            ),
        ] {
            let mut bad = good.clone();
            *bad.pointer_mut(path).unwrap() = value;
            let error = Document::decode(bad).unwrap_err();
            assert!(
                error.message.contains(path) && !error.hint.is_empty(),
                "{error:?}"
            );
        }
        for key in ["model", "basis_sha256"] {
            for value in [Value::Null, json!("wrong"), json!(5)] {
                let bad = json!({"schema":SUBJECT_SCHEMA, "request":person.request, (key):value});
                assert_eq!(Document::decode(bad).unwrap_err().code, "model_mismatch");
                let bad = json!({"schema":SUBJECT_SCHEMA, "request":person.request, "report":{(key):value}});
                assert_eq!(Document::decode(bad).unwrap_err().code, "model_mismatch");
            }
        }
        let duplicate = br#"{"data":{"person":{"id":"x","\u0069d":"y"}}}"#;
        assert!(
            Document::from_json(duplicate)
                .unwrap_err()
                .message
                .contains("/data/person/id")
        );
        Document::from_json(&serde_json::to_vec(&person.request).unwrap()).unwrap();
        Document::decode(json!({"schema":SUBJECT_SCHEMA,"request":person.request})).unwrap();
    }
}
