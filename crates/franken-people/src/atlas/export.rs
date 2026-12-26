use super::{limb::Carrier, *};
use crate::gltf::{Buffer, animation, joint_nodes, orientation, validate_samples, y_up};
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
        "tooth" => [0.88, 0.79, 0.62],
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
pub(super) fn face_normals(points: &[Point], faces: &[[u32; 3]]) -> Vec<Point> {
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
    motions: Vec<(usize, &'static str, usize)>,
    skins: Vec<Value>,
}
impl Scene {
    /// Lets the node `at` follow a bone that moves by itself.
    fn carry(&mut self, node: &mut Value, at: usize, bone: &dyn Carrier, samples: &[Sample]) {
        let mut moves: Vec<_> = samples.iter().map(|s| bone.motion(&s.frame)).collect();
        for i in 1..moves.len() {
            // Keep neighbouring keys on the same side, or a viewer turns the long way.
            if moves[i].0.dot(&moves[i - 1].0) < 0. {
                let q = moves[i].0;
                moves[i].0 = Q::new(-q.x, -q.y, -q.z, -q.w);
            }
        }
        node["rotation"] = json!(orientation(moves[0].0));
        node["translation"] = json!(y_up(moves[0].1));
        if moves.windows(2).any(|w| w[0] != w[1]) {
            let turns = moves.iter().map(|m| orientation(m.0));
            let turns = self.data.floats(turns, "VEC4", false, false);
            let shifts = moves.iter().map(|m| y_up(m.1));
            let shifts = self.data.floats(shifts, "VEC3", false, false);
            self.motions.push((at, "rotation", turns));
            self.motions.push((at, "translation", shifts));
        }
    }

    /// A skin over the two bones around a disc, which stand below one node of their own.
    fn hang(&mut self, id: &str, bones: [&dyn Carrier; 2], samples: &[Sample]) -> usize {
        let root = self.nodes.len();
        let ends = [root + 1, root + 2];
        self.roots.push(root);
        self.nodes
            .push(json!({"name":format!("{id} between"),"children":ends}));
        for ((at, bone), name) in ends.into_iter().zip(bones).zip(["below", "above"]) {
            let mut node = json!({"name":format!("{id} {name}")});
            self.carry(&mut node, at, bone, samples);
            self.nodes.push(node);
        }
        self.skins
            .push(json!({"name":id,"skeleton":root,"joints":ends}));
        self.skins.len() - 1
    }

    fn push(
        &mut self,
        part: &Element,
        mut mesh: Mesh,
        bindings: Option<&[Binding]>,
        shell: bool,
        samples: &[Sample],
    ) {
        let mut attributes = json!({});
        // Some bones follow no single joint, so each becomes a node that moves by itself.
        let carrier = bindings.and_then(|items| items.first()?.carrier.clone());
        // A disc hangs between two of them.
        let upper = bindings.and_then(|items| Some(items.first()?.upper.clone()?.0));
        if let Some(items) = bindings {
            let mut joints = Vec::with_capacity(items.len() * 4);
            for (i, b) in items.iter().enumerate() {
                mesh.vertices[i] = b.rest_m;
                joints.extend_from_slice(&if upper.is_some() {
                    // The lower end of a disc has no upper influence.
                    // Write index zero for an unused glTF weight lane.
                    [0, u8::from(b.lanes()[1] as f32 > 0.), 0, 0]
                } else {
                    b.joints
                });
            }
            if carrier.is_none() || upper.is_some() {
                attributes["JOINTS_0"] =
                    json!(
                        self.data
                            .write(&joints, "VEC4", 5121, items.len(), Some(34962))
                    );
                attributes["WEIGHTS_0"] =
                    json!(
                        self.data
                            .floats(items.iter().map(Binding::lanes), "VEC4", true, false)
                    );
            }
        }
        attributes["POSITION"] =
            json!(
                self.data
                    .floats(mesh.vertices.iter().copied().map(y_up), "VEC3", true, true)
            );
        let normals = face_normals(&mesh.vertices, &mesh.triangles);
        let calf = bindings.and_then(|items| {
            let field = items.iter().find_map(|b| b.calf)?;
            let weights: Vec<_> = samples.iter().map(|s| field.weight(&s.frame)).collect();
            if !weights.iter().any(|&w| w > 0.) {
                return None;
            }
            let shifts = items
                .iter()
                .map(|b| [0., -b.calf.map_or(0., |m| m.travel_m), 0.]);
            let moved: Vec<_> = mesh
                .vertices
                .iter()
                .copied()
                .zip(shifts.clone())
                .map(|(p, d)| add(p, d))
                .collect();
            let n = items.len();
            let positions = self.data.sparse_delta(shifts, n, true);
            let directions = self.data.sparse_delta(
                face_normals(&moved, &mesh.triangles)
                    .into_iter()
                    .zip(&normals)
                    .map(|(a, &b)| sub(a, b)),
                n,
                false,
            );
            if weights.windows(2).any(|w| w[0] != w[1]) {
                let output = self
                    .data
                    .floats(weights.iter().map(|&w| [w]), "SCALAR", false, false);
                self.motions.push((self.nodes.len(), "weights", output));
            }
            Some((positions, directions, weights[0]))
        });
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
        if let (Some(below), Some(above)) = (&carrier, &upper) {
            let bones = [below.as_ref(), above.as_ref()];
            node["skin"] = json!(self.hang(&part.id, bones, samples));
        } else if let Some(bone) = &carrier {
            self.carry(&mut node, self.nodes.len(), bone.as_ref(), samples);
        } else if bindings.is_some() {
            node["skin"] = json!(0);
        }
        self.meshes.push(json!({"name":name,"primitives":[{"attributes":attributes,"indices":indices,"material":slot}]}));
        if let Some((positions, directions, weight)) = calf {
            let draw = self.meshes.last_mut().expect("just appended mesh");
            draw["primitives"][0]["targets"] = json!([{"POSITION":positions,"NORMAL":directions}]);
            draw["extras"]["targetNames"] = json!(["Calf"]);
            draw["weights"] = json!([weight]);
        }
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
                let (joints, weights) = w.compact();
                Binding {
                    rest_m,
                    calf: None,
                    carrier: None,
                    upper: None,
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
            &[],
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
            "# {CREDIT}\n# {LICENSE}\n# {SOURCE}\n# built from {}\n# metres, +X anatomical left, +Y posterior, +Z up. Sculta 2, micrometre encoding.\n",
            crate::program().source.short()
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
            motions: Vec::new(),
            skins: vec![],
        };
        let mut doc = json!({"asset":{"version":"2.0","generator":"FrankenPeople","copyright":CREDIT,"extras":{
            "license":LICENSE,"source":SOURCE,"digest":ATLAS_SHA256,"edition":"Sculta 2",
            "changes":"micrometre encoding, axis conversion, material assignment and optional transfer",
            "space":if fitted.is_some(){"registered"}else{"reference"}
        }},"scene":0});
        let mut registration = None;
        if let Some((b, samples)) = fitted {
            validate_samples(b, samples)?;
            crate::add_playback(&mut doc["asset"]["extras"], samples)?;
            scene.nodes = joint_nodes(b, &samples[0].frame);
            scene.roots.push(0);
            let reg = Registration::new(b);
            doc["asset"]["extras"]["registration"] = json!(reg.report());
            let inverse = b.inverse_binds(&mut scene.data);
            scene.skins.push(json!({"name":"Fitted rig","inverseBindMatrices":inverse,"skeleton":0,"joints":(0..JOINTS).collect::<Vec<_>>()}));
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
            scene.push(
                p,
                m,
                bindings.as_deref(),
                false,
                fitted.map_or(&[], |(_, frames)| frames),
            );
        }
        for (node, path, output) in scene.motions {
            crate::gltf::extra_channel(&mut doc, node, path, output);
        }
        doc["scenes"] = json!([{"nodes":scene.roots}]);
        doc["nodes"] = Value::Array(scene.nodes);
        doc["meshes"] = Value::Array(scene.meshes);
        if !scene.skins.is_empty() {
            doc["skins"] = Value::Array(scene.skins);
        }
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

    #[test]
    fn a_disc_names_the_upper_carrier_only_where_it_has_weight() {
        use crate::{EXAMPLE_CHILD, Pose, parse};
        let atlas = Atlas::open(include_bytes!("../../../../assets/anatomy.fpsolid")).unwrap();
        let body = Body::fit(&parse(EXAMPLE_CHILD).unwrap()).unwrap();
        let disc = atlas.element("DISC_L5").unwrap();
        let mesh = atlas.mesh(&disc.id).unwrap();
        let expected = Registration::new(&body).bind(disc, &mesh);
        let samples = [Sample {
            time_s: 0.,
            frame: body.pose(&Pose::preset("stand").unwrap()).unwrap(),
        }];
        let bytes = atlas
            .glb(&[disc], Some((&body, &samples)), false, || Ok(()))
            .unwrap();
        let file = ::gltf::Gltf::from_slice(&bytes).unwrap();
        let node = file.nodes().find(|n| n.mesh().is_some()).unwrap();
        assert_eq!(node.skin().unwrap().joints().count(), 2);
        let draw = node.mesh().unwrap().primitives().next().unwrap();
        let reader = draw.reader(|_| file.blob.as_deref());
        let joints = reader.read_joints(0).unwrap().into_u16();
        let weights = reader.read_weights(0).unwrap().into_f32();
        assert_eq!(joints.len(), expected.len());
        assert_eq!(weights.len(), expected.len());
        let mut ends = [false; 2];
        for ((j, w), binding) in joints.zip(weights).zip(expected) {
            let share = binding.lanes()[1];
            assert_eq!(w, [(1. - share) as f32, share as f32, 0., 0.]);
            assert_eq!(j, [0, u16::from(w[1] > 0.), 0, 0]);
            ends[0] |= w[1] == 0.;
            ends[1] |= w[0] == 0.;
        }
        assert_eq!(ends, [true; 2]);
    }

    #[test]
    fn final_knee_bend_moves_only_the_corresponding_calf_bellies() {
        use crate::{EXAMPLE_CHILD, Pose, parse};
        use ::gltf::animation::util::ReadOutputs;
        let atlas = Atlas::open(include_bytes!("../../../../assets/anatomy.fpsolid")).unwrap();
        let body = Body::fit(&parse(EXAMPLE_CHILD).unwrap()).unwrap();
        let parts = [
            "SOLEUS_L",
            "GASTROCNEMIUS_LATERAL_HEAD_L",
            "GASTROCNEMIUS_MEDIAL_HEAD_L",
            "SOLEUS_R",
            "GASTROCNEMIUS_LATERAL_HEAD_R",
            "GASTROCNEMIUS_MEDIAL_HEAD_R",
            "TIBIA_L",
        ]
        .map(|id| atlas.element(id).unwrap());
        let registration = Registration::new(&body);
        let sample = |time_s, left, right| {
            let mut pose = Pose::preset("stand").unwrap();
            pose.set("left.knee", left).unwrap();
            pose.set("right.knee", right).unwrap();
            Sample {
                time_s,
                frame: body.pose(&pose).unwrap(),
            }
        };
        let samples = [
            sample(0., 116., 60.),
            sample(0.5, 130., 60.),
            sample(1., 125., 130.),
            sample(1.5, 60., 116.),
        ];
        let export = |frames: &[Sample], overlay| {
            let bytes = atlas
                .glb(&parts, Some((&body, frames)), overlay, || Ok(()))
                .unwrap();
            ::gltf::Gltf::from_slice(&bytes).unwrap()
        };
        let inactive = export(&samples[..1], false);
        assert!(inactive.meshes().all(|m| m.weights().is_none()));
        // An isolated key is a new clip. The same shape at a nonzero
        // start time must still be rejected by the ordinary clip guard.
        assert_eq!(
            atlas
                .glb(&parts, Some((&body, &samples[1..2])), false, || Ok(()))
                .unwrap_err()
                .code,
            "invalid_clip"
        );
        let single = export(&[sample(0., 130., 60.)], false);
        for (i, m) in single.meshes().enumerate() {
            assert_eq!(m.weights(), if i < 3 { Some(&[1.][..]) } else { None });
        }
        let moving = export(&samples, true);
        let blob = moving.blob.as_deref().unwrap();
        let source = |_: ::gltf::Buffer| Some(blob);
        let animation = moving.animations().next().unwrap();
        // Mesh zero is the fitted envelope. The animation must also reach
        // each muscle draw at its own node, without touching the tibia.
        for (i, part) in parts.into_iter().enumerate() {
            let mesh = moving.meshes().nth(i + 1).unwrap();
            let primitive = mesh.primitives().next().unwrap();
            let reader = primitive.reader(source);
            let mut morphs = reader.read_morph_targets();
            let mut channels = animation.channels().filter(|channel| {
                channel
                    .target()
                    .node()
                    .mesh()
                    .is_some_and(|m| m.index() == mesh.index())
            });
            if part.layer == "bone" {
                assert!(channels.next().is_none() && morphs.next().is_none());
                continue;
            }
            let (delta, normal, _) = morphs.next().unwrap();
            assert!(morphs.next().is_none());
            assert!(normal.unwrap().any(|v| v != [0.; 3]));
            let delta: Vec<_> = delta.unwrap().collect();
            let channel = channels.next().unwrap();
            assert!(channels.next().is_none());
            let ReadOutputs::MorphTargetWeights(values) =
                channel.reader(source).read_outputs().unwrap()
            else {
                panic!("expected calf channel")
            };
            let keys: Vec<f32> = values.into_f32().collect();
            assert_eq!(keys.len(), samples.len());
            assert_eq!(keys[0], 0.);
            assert_eq!(keys[3], 0.);
            if i < 3 {
                assert_eq!(keys[1], 1.);
                assert!(keys[2] > 0. && keys[2] < 1.);
            } else {
                assert_eq!(keys[1], 0.);
                assert_eq!(keys[2], 1.);
            }
            let original = atlas.mesh(&part.id).unwrap();
            let bindings = registration.bind(part, &original);
            assert_eq!(original.vertices.len(), delta.len());
            let mut moved = 0;
            for (&p, &d) in original.vertices.iter().zip(&delta) {
                if !(0.282..0.435).contains(&p[2]) {
                    assert_eq!(d, [0.; 3]);
                }
                if d != [0.; 3] {
                    assert!(d[0] == 0. && d[1] == 0. && d[2] > 0.);
                    moved += 1;
                }
            }
            assert!(moved > 0 && moved < delta.len());
            for (sample, w) in samples.iter().zip(keys) {
                let posed = registration.pose(&bindings, &sample.frame).unwrap();
                let records = reader
                    .read_positions()
                    .unwrap()
                    .zip(reader.read_joints(0).unwrap().into_u16())
                    .zip(reader.read_weights(0).unwrap().into_f32());
                for (((([x, y, z], joints), weights), &d), expected) in
                    records.zip(&delta).zip(posed)
                {
                    let p = [f64::from(x), -f64::from(z + w * d[2]), f64::from(y)];
                    let mut actual = [0.; 3];
                    for (joint, weight) in joints.into_iter().zip(weights) {
                        actual = add(
                            actual,
                            mul(
                                sample.frame.transform(&body, usize::from(joint), p),
                                weight.into(),
                            ),
                        );
                    }
                    assert!(
                        dist(actual, expected) < 2e-6,
                        "{} at {} s",
                        part.id,
                        sample.time_s
                    );
                }
            }
        }
    }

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
