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
    request: Request,
    schema: String,
    #[serde(default)]
    appearance: Appearance,
    pose: Option<Pose>,
    clip: Option<Clip>,
    fps: Option<u32>,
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
fn check_version(model: Option<&str>, basis: Option<&str>) -> Result<()> {
    if model.is_some_and(|m| m != MODEL_VERSION) || basis.is_some_and(|h| h != BASIS_SHA256) {
        return Err(Error::new(
            "model_mismatch",
            "The saved document targets a different body model",
            "Load a matching version or explicitly extract the request to fit it again.",
        ));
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
    pub fn decode(value: Value) -> Result<Self> {
        let mut d = match value.get("schema").and_then(Value::as_str) {
            None => Self::new(serde_json::from_value(value).map_err(Error::json)?),
            Some(SUBJECT_SCHEMA | MOTION_SCHEMA) => {
                let r: Record = serde_json::from_value(value).map_err(Error::json)?;
                check_version(r.model.as_deref(), r.basis_sha256.as_deref())?;
                if r.schema == SUBJECT_SCHEMA && (r.clip.is_some() || r.fps.is_some())
                    || r.schema == MOTION_SCHEMA && (r.pose.is_some() || r.clip.is_none())
                {
                    return Err(invalid());
                }
                Self {
                    request: r.request,
                    appearance: r.appearance,
                    clip: r.clip,
                    pose: r.pose,
                    fps: r.fps,
                }
            }
            Some(CLI_SCHEMA) if value["ok"] == true => {
                let data = &value["data"];
                let r = data
                    .get("request")
                    .or_else(|| data.pointer("/person/request"))
                    .ok_or_else(invalid)?;
                let mut doc = Self::new(serde_json::from_value(r.clone()).map_err(Error::json)?);
                if let Some(id) = data.get("id").or_else(|| data.pointer("/person/id"))
                    && *id != doc.request.resolve()?.id
                {
                    return Err(Error::new(
                        "identity_mismatch",
                        "The input ID does not match the measurements",
                        "Use a fresh result or pass only the SI request.",
                    ));
                }
                check_version(
                    data.pointer("/fit/model").and_then(Value::as_str),
                    data.pointer("/fit/basis_sha256").and_then(Value::as_str),
                )?;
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
        d.request = d.request.resolve()?.request;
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
}
