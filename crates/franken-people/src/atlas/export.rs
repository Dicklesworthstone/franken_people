use super::*;
use crate::gltf::{Buffer, animation, joint_nodes, validate_samples, y_up};
use crate::{Body, JOINTS, Sample, math::*};
use serde_json::{Value, json};
use std::fmt::Write;

fn material(p: &Element) -> (&str, [f64; 4]) {
    let mut name = p.layer.as_str();
    if name == "other" {
        let text = p.name.to_lowercase();
        for (key, terms) in [
            (
                "cardiac",
                &[
                    "heart",
                    "ventricular",
                    "mitral",
                    "myocard",
                    "tricuspid",
                    "atrium",
                    "aortic valve",
                ][..],
            ),
            ("respiratory", &["bronch", "lung", "trachea"]),
            ("hepatic", &["liver", "hepatovenous"]),
            ("renal", &["kidney", "renal pyramid", "spleen"]),
            (
                "neural",
                &["brain", "cereb", "gyrus", "thalam", "spinal cord", "pons"],
            ),
            (
                "viscera",
                &[
                    "stomach",
                    "ileum",
                    "intestine",
                    "colon",
                    "pancreas",
                    "bladder",
                    "duodenum",
                    "esophagus",
                ],
            ),
        ] {
            if terms.iter().any(|term| text.contains(term)) {
                name = key;
                break;
            }
        }
    }
    let c = match name {
        "bone" => [0.89, 0.74, 0.52],
        "tooth" => [0.92, 0.87, 0.76],
        "cartilage" | "disc" => [0.36, 0.66, 0.68],
        "ligament" => [0.36, 0.63, 0.77],
        "tendon" => [0.84, 0.75, 0.56],
        "muscle" => [0.54, 0.087, 0.057],
        "artery" => [0.78, 0.046, 0.031],
        "vein" => [0.028, 0.16, 0.45],
        "nerve" => [0.94, 0.58, 0.106],
        "neural" => [0.71, 0.5, 0.36],
        "respiratory" => [0.76, 0.28, 0.29],
        "cardiac" => [0.58, 0.079, 0.097],
        "hepatic" => [0.36, 0.064, 0.039],
        "renal" => [0.42, 0.085, 0.10],
        "viscera" => [0.75, 0.34, 0.22],
        "skin" => [0.07, 0.37, 0.43],
        _ => [0.39, 0.27, 0.21],
    };
    (name, [c[0], c[1], c[2], 1.])
}
/// Each triangle counts by its angle at the point. Counting by area lets the long slivers
/// along a cut edge outweigh the faces around them, and the edge then looks torn.
fn face_normals(points: &[Point], faces: &[[u32; 3]]) -> Vec<Point> {
    let mut normals = vec![[0.; 3]; points.len()];
    for triangle in faces {
        let p = triangle.map(|v| points[v as usize]);
        let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        let area = length(n);
        if area == 0. {
            continue;
        }
        for (i, &v) in triangle.iter().enumerate() {
            let (a, b) = (sub(p[(i + 1) % 3], p[i]), sub(p[(i + 2) % 3], p[i]));
            let sum = &mut normals[v as usize];
            *sum = add(*sum, mul(n, area.atan2(dot(a, b)) / area));
        }
    }
    for n in &mut normals {
        *n = if length(*n) > 1e-14 {
            unit(*n)
        } else {
            [0., 0., 1.]
        };
    }
    normals
}

struct Scene {
    data: Buffer,
    nodes: Vec<Value>,
    roots: Vec<usize>,
    meshes: Vec<Value>,
    materials: Vec<Value>,
    slots: BTreeMap<String, usize>,
}
impl Scene {
    fn push(&mut self, part: &Element, mut mesh: Mesh, bindings: Option<&[Binding]>, shell: bool) {
        let mut attributes = json!({});
        if let Some(items) = bindings {
            let mut joints = Vec::with_capacity(items.len() * 4);
            for (i, b) in items.iter().enumerate() {
                mesh.vertices[i] = b.rest_m;
                joints.extend_from_slice(&b.joints);
            }
            attributes["JOINTS_0"] =
                json!(
                    self.data
                        .write(&joints, "VEC4", 5121, items.len(), Some(34962))
                );
            attributes["WEIGHTS_0"] =
                json!(
                    self.data
                        .floats(items.iter().map(|b| b.weights), "VEC4", true, false)
                );
        }
        attributes["POSITION"] =
            json!(
                self.data
                    .floats(mesh.vertices.iter().copied().map(y_up), "VEC3", true, true)
            );
        let normals = face_normals(&mesh.vertices, &mesh.triangles);
        attributes["NORMAL"] =
            json!(
                self.data
                    .floats(normals.into_iter().map(y_up), "VEC3", true, false)
            );
        let idx = mesh
            .triangles
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>();
        let indices = self
            .data
            .write(&idx, "SCALAR", 5125, idx.len() / 4, Some(34963));
        let (key, mut color) = material(part);
        if shell {
            color = [0.062, 0.32, 0.43, 0.21];
        }
        let slot=*self.slots.entry(key.to_string()).or_insert_with(||{
            let i=self.materials.len();
            self.materials.push(json!({"name":key,"doubleSided":true,"alphaMode":if shell{"BLEND"}else{"OPAQUE"},
                "pbrMetallicRoughness":{"baseColorFactor":color,"metallicFactor":0.,"roughnessFactor":0.7}}));
            i
        });
        let name = format!("{} · {}", part.id, part.name);
        let mut node = json!({"name":name,"mesh":self.meshes.len(),"extras":{
            "id":part.id,"concept":part.concept,"layer":part.layer,"joint":part.main_joint,"span":part.span,
            "laterality":part.laterality(),"fittedEnvelope":shell}});
        if bindings.is_some() {
            node["skin"] = json!(0);
        }
        self.meshes.push(json!({"name":name,"primitives":[{"attributes":attributes,"indices":indices,"material":slot}]}));
        self.roots.push(self.nodes.len());
        self.nodes.push(node);
    }

    fn envelope(&mut self, b: &Body) {
        let part = Element {
            id: "FP".into(),
            name: "Fitted envelope".into(),
            concept: String::new(),
            layer: "envelope".into(),
            vertices: b.vertices.len(),
            triangles: b.triangles().len(),
            main_joint: 0,
            span: None,
            origin: None,
            offset: 0,
            length: 0,
        };
        let vertices = b.vertices.clone();
        let triangles = b
            .triangles()
            .iter()
            .map(|face| face.map(u32::from))
            .collect();
        let bindings = b
            .skin()
            .iter()
            .zip(&vertices)
            .map(|(w, &rest_m)| {
                let sum = w.weights[..4].iter().sum::<f64>();
                let weights = std::array::from_fn(|i| w.weights[i] / sum);
                let joints = std::array::from_fn(|i| if weights[i] > 0. { w.joints[i] } else { 0 });
                Binding {
                    rest_m,
                    weights,
                    joints,
                }
            })
            .collect::<Vec<_>>();
        self.push(
            &part,
            Mesh {
                vertices,
                triangles,
            },
            Some(&bindings),
            true,
        );
    }
}

impl Atlas<'_> {
    /// OBJ retains Z-up coordinates in metres. A reference export is a direct
    /// decode of the quantized archive. A fitted export evaluates all weights.
    pub fn obj(
        &self,
        parts: &[&Element],
        fitted: Option<(&Body, &crate::Frame)>,
        mut checkpoint: impl FnMut() -> Result<()>,
    ) -> Result<String> {
        self.check_selection(parts)?;
        let mut out = format!(
            "# {CREDIT}\n# {LICENSE}\n# {SOURCE}\n# metres, +X anatomical left, +Y posterior, +Z up. Sculta 2, micrometre encoding.\n"
        );
        let reg = fitted.map(|(b, _)| Registration::new(b));
        if let Some(reg) = &reg {
            writeln!(
                out,
                "# {}",
                serde_json::to_string(&reg.report()).map_err(Error::json)?
            )
            .expect("writing a String");
        }
        let mut start = 1;
        for &part in parts {
            checkpoint()?;
            let mesh = self.mesh(&part.id)?;
            let positions = match (&reg, fitted) {
                (Some(r), Some((_, f))) => r.pose(&r.bind(part, &mesh), f)?,
                _ => mesh.vertices,
            };
            writeln!(out, "# {} {}\no {}", part.concept, part.name, part.id)
                .expect("writing a String");
            for &[x, y, z] in &positions {
                writeln!(out, "v {x:.9} {y:.9} {z:.9}").expect("writing a String");
            }
            for [a, b, c] in mesh.triangles {
                writeln!(out, "f {} {} {}", a + start, b + start, c + start)
                    .expect("writing a String");
            }
            start += positions.len() as u32;
        }
        Ok(out)
    }
    fn check_selection(&self, parts: &[&Element]) -> Result<()> {
        let mut seen = BTreeSet::new();
        if parts.is_empty() {
            return Err(missing("empty selection"));
        }
        for p in parts {
            if !std::ptr::eq(*p, self.element(&p.id)?) || !seen.insert(&p.id) {
                return Err(Error::new(
                    "invalid_selection",
                    "Duplicate or foreign anatomy element",
                    "Use select() on this atlas.",
                ));
            }
        }
        Ok(())
    }
    pub fn glb(
        &self,
        parts: &[&Element],
        fitted: Option<(&Body, &[Sample])>,
        overlay: bool,
        mut checkpoint: impl FnMut() -> Result<()>,
    ) -> Result<Vec<u8>> {
        self.check_selection(parts)?;
        if overlay && fitted.is_none() {
            return Err(Error::new(
                "usage",
                "An envelope requires a fitted person",
                "Specify a subject or remove --overlay.",
            ));
        }
        let mut scene = Scene {
            data: Buffer::default(),
            nodes: vec![],
            roots: vec![],
            meshes: vec![],
            materials: vec![],
            slots: BTreeMap::new(),
        };
        let mut doc = json!({"asset":{"version":"2.0","generator":"FrankenPeople","copyright":CREDIT,"extras":{
            "license":LICENSE,"source":SOURCE,"digest":ATLAS_SHA256,"edition":"Sculta 2",
            "changes":"micrometre encoding, axis conversion, material assignment and optional transfer",
            "space":if fitted.is_some(){"registered"}else{"reference"}
        }},"scene":0});
        let mut registration = None;
        if let Some((b, samples)) = fitted {
            validate_samples(b, samples)?;
            scene.nodes = joint_nodes(b, &samples[0].frame);
            scene.roots.push(0);
            let reg = Registration::new(b);
            doc["asset"]["extras"]["registration"] = json!(reg.report());
            let inverse = b.inverse_binds(&mut scene.data);
            doc["skins"] = json!([{"name":"Fitted rig","inverseBindMatrices":inverse,"skeleton":0,"joints":(0..JOINTS).collect::<Vec<_>>()}]);
            if samples.len() > 1 {
                doc["animations"] = json!([animation(&mut scene.data, samples)]);
            }
            if overlay {
                scene.envelope(b);
            }
            registration = Some(reg);
        }
        for &p in parts {
            checkpoint()?;
            let m = self.mesh(&p.id)?;
            let bindings = registration.as_ref().map(|r| r.bind(p, &m));
            scene.push(p, m, bindings.as_deref(), false);
        }
        doc["scenes"] = json!([{"nodes":scene.roots}]);
        doc["nodes"] = Value::Array(scene.nodes);
        doc["meshes"] = Value::Array(scene.meshes);
        doc["materials"] = Value::Array(scene.materials);
        if overlay && let Some((b, samples)) = fitted {
            b.write_flexion(&mut scene.data, &mut doc, samples);
        }
        checkpoint()?;
        scene.data.pack(doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Some corners of this cube touch one triangle of a side and some touch two.
    #[test]
    fn normals_do_not_depend_on_how_a_side_is_split() {
        let points: Vec<Point> = (0..8)
            .map(|i| [0, 1, 2].map(|k| f64::from(i >> k & 1)))
            .collect();
        let sides = [
            [0, 4, 6, 2],
            [1, 3, 7, 5],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 2, 3, 1],
            [4, 5, 7, 6],
        ];
        let faces: Vec<_> = (sides.iter())
            .flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]])
            .collect();
        for (p, n) in points.iter().zip(face_normals(&points, &faces)) {
            let out = unit(p.map(|x| 2. * x - 1.));
            assert!(dist(n, out) < 1e-12, "{p:?} {n:?}");
        }
    }
}
