//! Local browser and Node bindings. No filesystem paths, services or host clocks.
#![forbid(unsafe_code)]

mod mechanics;

use franken_people::atlas::{ATLAS_BYTES, ATLAS_SHA256, Atlas};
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
        Document::from_json(input.as_bytes())?.body()
    } else {
        Body::fit(&parse(input)?)
    }
}

fn posture(input: &str) -> Result<Pose> {
    limit(input)?;
    if input.trim_start().starts_with('{') {
        franken_people::read_json(input.as_bytes())
    } else {
        Pose::preset(input)
    }
}

fn motion(body: &Body, input: &str, duration_s: f64, fps: u32) -> Result<Clip> {
    limit(input)?;
    if input.trim_start().starts_with('{') {
        Clip::decode(franken_people::json_input(input.as_bytes())?)
    } else {
        Ok(Clip::named(body, input, duration_s, fps, None)?.0)
    }
}

/// A fitted subject reused across animation, measurement and visualization calls.
#[wasm_bindgen]
pub struct Model(Body);

impl Model {
    fn site_json(&self, request: &str, samples: &[franken_people::Sample]) -> Result<String> {
        let query = franken_people::read_json(request.as_bytes())?;
        let report = self.0.site_report(&query, samples, || Ok(()))?;
        serde_json::to_string(&report).map_err(Error::json)
    }

    fn samples(
        &self,
        input: &str,
        duration_s: f64,
        fps: u32,
    ) -> Result<Vec<franken_people::Sample>> {
        let clip = motion(&self.0, input, duration_s, fps)?;
        Ok(clip.sample(&self.0, fps)?.0)
    }

    fn frame(&self, input: &str) -> Result<franken_people::Frame> {
        if input == "fitted_bind" {
            Ok(self.0.bind_frame())
        } else {
            self.0.pose(&posture(input)?)
        }
    }

    fn cut(&self, pose: &str, plane: &str, paths: bool) -> Result<String> {
        limit(plane)?;
        let plane = franken_people::read_json(plane.as_bytes())?;
        let posed = if pose == "fitted_bind" {
            None
        } else {
            Some((pose, posture(pose)?))
        };
        Ok(json!(self.0.section_report(&plane, paths, posed)?).to_string())
    }
}

#[wasm_bindgen]
impl Model {
    #[wasm_bindgen(constructor)]
    pub fn new(input: &str) -> std::result::Result<Model, JsValue> {
        load(input).map(Self).map_err(wire)
    }

    /// Fit a local UTF-8 request or saved document. The same version,
    /// identity and size checks apply as for the JSON string constructor.
    pub fn from_json(bytes: &[u8]) -> std::result::Result<Model, JsValue> {
        Document::from_json(bytes)
            .and_then(|d| d.body())
            .map(Self)
            .map_err(wire)
    }

    pub fn inspect(&self) -> String {
        json!({"schema":"frankenpeople.inspect/1","person":self.0.person(),"fit":self.0.report(),"appearance":self.0.appearance()})
            .to_string()
    }

    pub fn measure(&self, paths: bool) -> std::result::Result<String, JsValue> {
        Ok(json!(self.0.measure(paths).map_err(wire)?).to_string())
    }

    /// Cut the posed triangles in body space. Pass "fitted_bind" for the
    /// reference posture and a JSON plane with origin_m and normal triples.
    pub fn section(
        &self,
        pose: &str,
        plane: &str,
        paths: bool,
    ) -> std::result::Result<String, JsValue> {
        self.cut(pose, plane, paths).map_err(wire)
    }
    pub fn style(&mut self, input: &str) -> std::result::Result<(), JsValue> {
        limit(input).map_err(wire)?;
        let style = franken_people::read_json(input.as_bytes()).map_err(wire)?;
        self.0 = self.0.clone().with_appearance(style);
        Ok(())
    }

    pub fn joints(&self, pose: &str) -> std::result::Result<String, JsValue> {
        let f = self.frame(pose).map_err(wire)?;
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
        let f = self.frame(input).map_err(wire)?;
        self.0.posed_glb(&f).map_err(wire)
    }

    /// Aim a still pose at a body-space point in metres. Pass the returned
    /// pose JSON to portrait, pose or joints.
    pub fn look_at(
        &self,
        pose: &str,
        x_m: f64,
        y_m: f64,
        z_m: f64,
    ) -> std::result::Result<String, JsValue> {
        let aimed = self
            .0
            .look_at(&posture(pose).map_err(wire)?, [x_m, y_m, z_m])
            .map_err(wire)?;
        serde_json::to_string(&aimed)
            .map_err(Error::json)
            .map_err(wire)
    }

    /// The detailed head study with procedural skin and eyes, as a GLB.
    pub fn portrait(&self, pose: &str) -> std::result::Result<Vec<u8>, JsValue> {
        let frame = self.0.pose(&posture(pose).map_err(wire)?).map_err(wire)?;
        self.0
            .portrait_glb(&[franken_people::Sample { time_s: 0., frame }])
            .map_err(wire)
    }

    pub fn animate(
        &self,
        input: &str,
        duration_s: f64,
        fps: u32,
    ) -> std::result::Result<Vec<u8>, JsValue> {
        let samples = self.samples(input, duration_s, fps).map_err(wire)?;
        self.0.glb(&samples, Weights::Four).map_err(wire)
    }

    /// Moving head study. As in animate, only a named motion uses duration_s.
    /// A clip or saved motion supplies its own key times.
    pub fn animate_portrait(
        &self,
        input: &str,
        duration_s: f64,
        fps: u32,
    ) -> std::result::Result<Vec<u8>, JsValue> {
        let samples = self.samples(input, duration_s, fps).map_err(wire)?;
        self.0.portrait_glb(&samples).map_err(wire)
    }

    pub fn obj(&self, pose: &str) -> std::result::Result<String, JsValue> {
        let f = self.frame(pose).map_err(wire)?;
        self.0.obj(&f).map_err(wire)
    }
    /// Capture at one pose or follow previously saved sites.
    pub fn sites(&self, pose: &str, request: &str) -> std::result::Result<String, JsValue> {
        let frame = self.frame(pose).map_err(wire)?;
        self.site_json(request, &[franken_people::Sample { time_s: 0., frame }])
            .map_err(wire)
    }

    /// Use the first motion sample for acquisition. Keep the weights fixed thereafter.
    pub fn animate_sites(
        &self,
        input: &str,
        duration_s: f64,
        fps: u32,
        request: &str,
    ) -> std::result::Result<String, JsValue> {
        let samples = self.samples(input, duration_s, fps).map_err(wire)?;
        self.site_json(request, &samples).map_err(wire)
    }

    pub fn probe(
        &self,
        pose: &str,
        x: f64,
        y: f64,
        z: f64,
    ) -> std::result::Result<String, JsValue> {
        let f = self.frame(pose).map_err(wire)?;
        let hit = self
            .0
            .collider(&f)
            .map_err(wire)?
            .query([x, y, z])
            .map_err(wire)?;
        Ok(json!(hit).to_string())
    }

    /// Open the separate atlas for one query. For repeated calls,
    /// use a shared [Anatomy] across models and poses.
    pub fn anatomy(&self, atlas: &[u8], query: &str) -> std::result::Result<Vec<u8>, JsValue> {
        self.anatomy_glb(AtlasInput::Bytes(atlas), query)
    }
}

/// A verified atlas independent of the fitted person. Release it with
/// `free()` after the last export. Only selected mesh blocks are inflated.
#[wasm_bindgen]
pub struct Anatomy(Atlas<'static>);

#[wasm_bindgen]
impl Anatomy {
    #[wasm_bindgen(constructor)]
    pub fn new(bytes: Vec<u8>) -> std::result::Result<Anatomy, JsValue> {
        Atlas::open_owned(bytes).map(Self).map_err(wire)
    }

    pub fn glb(&self, model: &Model, query: &str) -> std::result::Result<Vec<u8>, JsValue> {
        model.anatomy_glb(AtlasInput::Verified(&self.0), query)
    }
}

enum AtlasInput<'a> {
    Bytes(&'a [u8]),
    Verified(&'a Atlas<'static>),
}

impl Model {
    fn anatomy_glb(
        &self,
        atlas: AtlasInput<'_>,
        query: &str,
    ) -> std::result::Result<Vec<u8>, JsValue> {
        use franken_people::Sample;
        limit(query).map_err(wire)?;
        let q = franken_people::json_input(query.as_bytes()).map_err(wire)?;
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
        // Keep the one-shot API's query errors ahead of atlas validation.
        let opened;
        let a = match atlas {
            AtlasInput::Bytes(bytes) => {
                opened = Atlas::open(bytes).map_err(wire)?;
                &opened
            }
            AtlasInput::Verified(a) => a,
        };
        let parts = a.select(&layers, &terms).map_err(wire)?;
        let frame = self.frame(pose).map_err(wire)?;
        a.glb(
            &parts,
            Some((&self.0, &[Sample { time_s: 0., frame }])),
            overlay,
            || Ok(()),
        )
        .map_err(wire)
    }
}

/// Runs when the module loads.
#[wasm_bindgen(start)]
fn start() {
    franken_people::built_from(env!("FP_PROGRAM")).expect("the build script writes this text");
}

#[wasm_bindgen]
pub fn capabilities() -> String {
    json!({"schema":"frankenpeople.wasm/1","controls":franken_people::controls(),
        "poses":franken_people::POSES,"motions":franken_people::CLIPS,
        "animation":["animate","animate_portrait","animate_sites"],"sites":"frankenpeople.sites/1",
        "limits":{"note_utf8_bytes":franken_people::MAX_NOTE_BYTES,"input_bytes":MAX_INPUT_BYTES},
        "anatomy":{"bytes":ATLAS_BYTES,"sha256":ATLAS_SHA256},
        "reference_pose":"fitted_bind","section":{"plane":["origin_m","normal"],"units":"m"},
        "basis_sha256":franken_people::BASIS_SHA256,"formats":["glb","obj"],
        "program":franken_people::program()})
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_module_says_what_it_was_built_from() {
        start();
        let said: serde_json::Value = serde_json::from_str(&capabilities()).unwrap();
        let built: serde_json::Value = serde_json::from_str(env!("FP_PROGRAM")).unwrap();
        assert_eq!(said["program"], built);
        assert!(built["revision"].is_string() && built["beside"]["franken_threed"].is_object());
    }

    #[test]
    fn aimed_pose_can_go_back_to_the_player() {
        let model = Model(load(franken_people::EXAMPLE_ADULT).unwrap());
        let goal = [0.1, -1., 1.64];
        let out = model.look_at("stand", goal[0], goal[1], goal[2]).unwrap();
        let p = posture(&out).unwrap();
        assert!(p.angle("converge") > 0.);
        let expected = model
            .0
            .look_at(&Pose::preset("stand").unwrap(), goal)
            .unwrap();
        for key in ["eyes", "eyes_up", "converge"] {
            assert!((p.angle(key) - expected.angle(key)).abs() < 1e-10);
        }
        model.frame(&out).unwrap();
    }

    #[test]
    fn horizontal_cuts_match_the_bind_measurement() {
        let model = Model(load(franken_people::EXAMPLE_ADULT).unwrap());
        let measurements = model.0.measure(true).unwrap();
        let waist = measurements
            .sections
            .iter()
            .find(|r| r.name == "waist_m")
            .unwrap();
        let plane = json!(waist.plane).to_string();
        let cut = model.cut("fitted_bind", &plane, true).unwrap();
        let data: serde_json::Value = serde_json::from_str(&cut).unwrap();
        assert_eq!(data["id"], model.0.person().id);
        assert_eq!(data["model"], measurements.model);
        assert_eq!(data["basis_sha256"], measurements.basis_sha256);
        assert_eq!(data["frame"], "fitted_bind");
        assert_eq!(data["posture"], "fitted_bind");
        assert_eq!(data["pose"], serde_json::Value::Null);
        assert_eq!(data["section"]["open_components"], 0);
        assert_eq!(data["section"]["rings"][0], json!(waist.ring));
        let custom = r#"{"angles_deg":{"left.elbow":90}}"#;
        let cut = model.cut(custom, &plane, false).unwrap();
        let data: serde_json::Value = serde_json::from_str(&cut).unwrap();
        assert_eq!(data["frame"], "posed");
        assert_eq!(data["posture"], custom);
        assert_eq!(data["pose"]["angles_deg"]["left.elbow"], 90.);
        let mut invalid = json!(waist.plane);
        invalid["normal"] = json!([0., 0., 0.]);
        assert!(model.cut("stand", &invalid.to_string(), true).is_err());
        assert!(model.cut("fitted_bind", "{}", false).is_err());
        assert!(
            model
                .cut("fitted_bind", &" ".repeat(MAX_INPUT_BYTES + 1), true)
                .is_err()
        );
        assert!(model.cut("imaginary", &plane, false).is_err());
    }
    #[test]
    fn bounded_inputs() {
        let b = load(franken_people::EXAMPLE_ADULT).unwrap();
        let encoded = serde_json::to_string(&b.person().request).unwrap();
        let text = Model(load(&encoded).unwrap());
        let local = Model::from_json(encoded.as_bytes()).unwrap();
        assert_eq!(local.0.person(), b.person());
        assert_eq!(local.inspect(), text.inspect());
        assert!(load(&"a".repeat(MAX_INPUT_BYTES + 1)).is_err());
        assert!(posture("{\"unknown\":true}").is_err());
        assert!(motion(&b, "{}", 1., 24).is_err());
        assert!(motion(&b, "walk", 1., 24).is_ok());
    }
}
