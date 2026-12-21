//! Local browser and Node bindings. No filesystem paths, services or host clocks.
#![forbid(unsafe_code)]

use franken_people::{Body, Clip, Document, Error, MAX_INPUT_BYTES, Pose, Result, Weights, parse};
use serde_json::json;
use wasm_bindgen::prelude::*;

fn wire(e: Error) -> JsValue {
    JsValue::from_str(&json!({"ok":false,"error":e}).to_string())
}

fn limit(s: &str) -> Result<()> {
    if s.len() > MAX_INPUT_BYTES {
        return Err(Error::new(
            "too_large",
            "Input exceeds one MiB",
            "Pass a compact request or clip.",
        ));
    }
    Ok(())
}

fn load(input: &str) -> Result<Body> {
    limit(input)?;
    if input.trim_start().starts_with('{') {
        Document::decode(serde_json::from_str(input).map_err(Error::json)?)?.body()
    } else {
        Body::fit(&parse(input)?)
    }
}

fn posture(input: &str) -> Result<Pose> {
    limit(input)?;
    if input.trim_start().starts_with('{') {
        serde_json::from_str(input).map_err(Error::json)
    } else {
        Pose::preset(input)
    }
}

fn motion(input: &str, duration_s: f64) -> Result<Clip> {
    limit(input)?;
    if input.trim_start().starts_with('{') {
        serde_json::from_str(input).map_err(Error::json)
    } else {
        Clip::preset(input, duration_s)
    }
}

/// A fitted subject reused across animation, measurement and visualization calls.
#[wasm_bindgen]
pub struct Model(Body);

#[wasm_bindgen]
impl Model {
    #[wasm_bindgen(constructor)]
    pub fn new(input: &str) -> std::result::Result<Model, JsValue> {
        load(input).map(Self).map_err(wire)
    }

    pub fn inspect(&self) -> String {
        json!({"schema":"frankenpeople.inspect/1","person":self.0.person(),"fit":self.0.report(),"appearance":self.0.appearance()})
            .to_string()
    }

    pub fn measure(&self, paths: bool) -> std::result::Result<String, JsValue> {
        Ok(json!(self.0.measure(paths).map_err(wire)?).to_string())
    }
    pub fn style(&mut self, input: &str) -> std::result::Result<(), JsValue> {
        limit(input).map_err(wire)?;
        let style = serde_json::from_str(input)
            .map_err(Error::json)
            .map_err(wire)?;
        self.0 = self.0.clone().with_appearance(style);
        Ok(())
    }

    pub fn joints(&self, pose: &str) -> std::result::Result<String, JsValue> {
        let f = self.0.pose(&posture(pose).map_err(wire)?).map_err(wire)?;
        let points = self
            .0
            .joints()
            .iter()
            .map(|j| f.landmark(&self.0, &j.name))
            .collect::<Result<Vec<_>>>()
            .map_err(wire)?;
        Ok(json!({"units":"m","landmarks":points}).to_string())
    }

    pub fn pose(&self, input: &str) -> std::result::Result<Vec<u8>, JsValue> {
        let f = self.0.pose(&posture(input).map_err(wire)?).map_err(wire)?;
        self.0.posed_glb(&f).map_err(wire)
    }

    pub fn animate(
        &self,
        input: &str,
        duration_s: f64,
        fps: u32,
    ) -> std::result::Result<Vec<u8>, JsValue> {
        let clip = motion(input, duration_s).map_err(wire)?;
        let (samples, _) = clip.sample(&self.0, fps).map_err(wire)?;
        self.0.glb(&samples, Weights::Four).map_err(wire)
    }

    pub fn obj(&self, pose: &str) -> std::result::Result<String, JsValue> {
        let f = self.0.pose(&posture(pose).map_err(wire)?).map_err(wire)?;
        self.0.obj(&f).map_err(wire)
    }
    pub fn probe(
        &self,
        pose: &str,
        x: f64,
        y: f64,
        z: f64,
    ) -> std::result::Result<String, JsValue> {
        let f = self.0.pose(&posture(pose).map_err(wire)?).map_err(wire)?;
        let hit = self
            .0
            .collider(&f)
            .map_err(wire)?
            .query([x, y, z])
            .map_err(wire)?;
        Ok(json!(hit).to_string())
    }

    /// Read an optional, separately distributed atlas. The default Wasm binary
    /// carries no atlas bytes. Query keys are layers, search, pose and overlay.
    pub fn anatomy(&self, atlas: &[u8], query: &str) -> std::result::Result<Vec<u8>, JsValue> {
        use franken_people::{Sample, atlas::Atlas};
        limit(query).map_err(wire)?;
        let q: serde_json::Value = serde_json::from_str(query)
            .map_err(Error::json)
            .map_err(wire)?;
        let bad = || {
            wire(Error::new(
                "usage",
                "Expected an anatomy query",
                "Use {\"layers\":[\"bone\"],\"pose\":\"stand\"}.",
            ))
        };
        let obj = q.as_object().ok_or_else(bad)?;
        if obj
            .keys()
            .any(|k| !matches!(k.as_str(), "layers" | "search" | "pose" | "overlay"))
        {
            return Err(bad());
        }
        let list = |k: &str| match q.get(k) {
            Some(items) => items
                .as_array()
                .ok_or_else(bad)?
                .iter()
                .map(|s| s.as_str().ok_or_else(bad))
                .collect::<std::result::Result<Vec<&str>, JsValue>>(),
            None => Ok(vec![]),
        };
        let layers = list("layers")?;
        let terms = list("search")?;
        if layers.is_empty() && terms.is_empty() {
            return Err(bad());
        }
        let pose = match obj.get("pose") {
            Some(s) => s.as_str().ok_or_else(bad)?,
            None => "stand",
        };
        let overlay = match obj.get("overlay") {
            Some(s) => s.as_bool().ok_or_else(bad)?,
            None => false,
        };
        let a = Atlas::open(atlas).map_err(wire)?;
        let parts = a.select(&layers, &terms).map_err(wire)?;
        let frame = self.0.pose(&posture(pose).map_err(wire)?).map_err(wire)?;
        a.glb(
            &parts,
            Some((&self.0, &[Sample { time_s: 0., frame }])),
            overlay,
            || Ok(()),
        )
        .map_err(wire)
    }
}

#[wasm_bindgen]
pub fn capabilities() -> String {
    json!({"schema":"frankenpeople.wasm/1","controls":franken_people::controls(),
        "poses":franken_people::POSES,"motions":franken_people::CLIPS,
        "basis_sha256":franken_people::BASIS_SHA256,"formats":["glb","obj"]})
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_inputs() {
        let b = load(franken_people::EXAMPLE_ADULT).unwrap();
        let encoded = serde_json::to_string(&b.person().request).unwrap();
        assert_eq!(load(&encoded).unwrap().person(), b.person());
        assert!(load(&"a".repeat(MAX_INPUT_BYTES + 1)).is_err());
        assert!(posture("{\"unknown\":true}").is_err());
        assert!(motion("{}", 1.).is_err());
    }
}
