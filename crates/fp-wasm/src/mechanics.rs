//! Hand targets, segment mass, balance and inverse loads for browsers and Node.
use crate::{Model, limit, motion, posture, wire};
use franken_people::{Carry, Clip, Error, Goal, Pinch, Result, Side};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

fn read<T: serde::de::DeserializeOwned>(input: &str) -> Result<T> {
    limit(input)?;
    serde_json::from_str(input).map_err(Error::json)
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reach {
    goals: Vec<Goal>,
    /// A preset name or a complete pose. Defaults to stand.
    #[serde(default)]
    pose: Value,
    #[serde(default = "yes")]
    trunk: bool,
    /// Accept the closest point when a target is out of range.
    #[serde(default)]
    nearest: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Close {
    side: Side,
    finger: Pinch,
    /// A preset name or a complete pose. Defaults to stand.
    #[serde(default)]
    pose: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Loads {
    /// A motion name or a clip. Defaults to squat.
    #[serde(default)]
    motion: Value,
    #[serde(default)]
    seconds: Option<f64>,
    #[serde(default)]
    fps: Option<u32>,
    #[serde(default)]
    carried: Vec<Carry>,
}

/// A JSON string stands for a preset name, and an object for the thing itself.
fn text(value: &Value, fallback: &str) -> String {
    match value {
        Value::Null => fallback.into(),
        Value::String(name) => name.clone(),
        other => other.to_string(),
    }
}

impl Model {
    fn solve(&self, input: &str) -> Result<String> {
        let r: Reach = read(input)?;
        let start = posture(&text(&r.pose, "stand"))?;
        let (pose, mut report) = if r.nearest {
            self.0.reach(&start, &r.goals, r.trunk)?
        } else {
            self.0.reach_exact(&start, &r.goals, r.trunk)?
        };
        report.trace.clear();
        Ok(json!({"pose":pose,"reach":report}).to_string())
    }

    fn close(&self, input: &str) -> Result<String> {
        let c: Close = read(input)?;
        let start = posture(&text(&c.pose, "stand"))?;
        let pose = self.0.pinch(&start, c.side, c.finger)?;
        let touch = self.0.touch(&self.0.pose(&pose)?, c.side, c.finger)?;
        Ok(json!({"pose":pose,"pinch":touch}).to_string())
    }

    fn demand(&self, input: &str) -> Result<String> {
        let l: Loads = read(input)?;
        let fps = l.fps.unwrap_or(24);
        let name = text(&l.motion, "squat");
        let seconds = l.seconds.unwrap_or(Clip::usual_s(&name));
        let clip = motion(&self.0, &name, seconds, fps)?;
        Ok(json!(self.0.loads(&clip, fps, &l.carried, || Ok(()))?).to_string())
    }
}

#[wasm_bindgen]
impl Model {
    /// Solve hand targets. Takes {"goals":[{"side":"left","target_m":[0.2,-0.4,1.2]}]}.
    pub fn reach(&self, input: &str) -> std::result::Result<String, JsValue> {
        self.solve(input).map_err(wire)
    }

    /// Close a thumb on a finger. Takes {"side":"left","finger":"index"}. The finger can also be
    /// middle, ring, little or key.
    pub fn pinch(&self, input: &str) -> std::result::Result<String, JsValue> {
        self.close(input).map_err(wire)
    }

    /// Segment masses in kg. Pass {} or fix some, such as {"left.shank":2.1}.
    pub fn mass(&self, known: &str) -> std::result::Result<String, JsValue> {
        let known: BTreeMap<String, f64> = read(known).map_err(wire)?;
        let model = self.0.mass_model_with(&known).map_err(wire)?;
        Ok(json!(model).to_string())
    }

    /// Centre of mass against the ground contact of one pose.
    pub fn balance(&self, pose: &str) -> std::result::Result<String, JsValue> {
        let run = || self.0.balance(&self.0.pose(&posture(pose)?)?);
        Ok(json!(run().map_err(wire)?).to_string())
    }

    /// Forces and joint moments that a motion needs. Takes {"motion":"squat","seconds":2}.
    pub fn loads(&self, input: &str) -> std::result::Result<String, JsValue> {
        self.demand(input).map_err(wire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load;

    #[test]
    fn json_calls_match_the_library() {
        let m = Model(load(franken_people::EXAMPLE_ADULT).unwrap());
        let goal = r#"{"goals":[{"side":"left","target_m":[0.2,-0.4,1.2]}]}"#;
        let out: Value = serde_json::from_str(&m.solve(goal).unwrap()).unwrap();
        assert_eq!(out["reach"]["reached"], true);
        // The returned pose is valid input for the next call.
        let next =
            json!({"pose":out["pose"],"goals":[{"side":"right","target_m":[-0.2,-0.4,1.2]}]});
        assert!(m.solve(&next.to_string()).is_ok());
        let far = r#"{"goals":[{"side":"left","target_m":[0.2,-3.0,1.2]}]}"#;
        assert_eq!(m.solve(far).unwrap_err().code, "unreachable");
        assert!(m.solve(r#"{"goals":[],"speed":1}"#).is_err());
        let closed = m.close(r#"{"side":"left","finger":"ring"}"#).unwrap();
        let closed: Value = serde_json::from_str(&closed).unwrap();
        assert!(closed["pinch"]["gap_mm"].as_f64().unwrap() < 0.2);
        let held = json!({"pose":closed["pose"],"goals":[{"side":"left","target_m":[0.2,-0.4,1.2],"site":"pinch"}]});
        assert!(m.solve(&held.to_string()).is_ok());
        assert!(m.close(r#"{"side":"left","finger":"toe"}"#).is_err());
        let walk: Value =
            serde_json::from_str(&m.demand(r#"{"motion":"walk","seconds":1.2}"#).unwrap()).unwrap();
        assert!(walk["peak_vertical_body_weights"].as_f64().unwrap() > 1.);
        assert!(m.demand(r#"{"motion":"fly"}"#).is_err());
    }
}
