//! Self-contained glTF 2.0 binary with a real joint hierarchy and inverse binds.
use crate::{Body, Error, Frame, JOINTS, MAX_SAMPLES, Point, Result, Sample, math::Q};
use serde_json::{Value, json};
mod flexion;
mod hold;
mod shading;
mod support;
mod weights;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Weights {
    /// One set. On overflow combine rigidly linked shares before keeping the strongest four.
    #[default]
    Four,
    /// Exact source influence count across JOINTS_0..2. Requires a compatible viewer.
    All,
}

pub(crate) fn study_material() -> Value {
    json!({"name":"Neutral anatomical inspection","pbrMetallicRoughness":{
        "baseColorFactor":[0.39,0.46,0.42,1.],"metallicFactor":0.,"roughnessFactor":0.63}})
}

pub(crate) fn y_up([x, y, z]: Point) -> Point {
    [x, z, -y]
}
pub(crate) fn orientation(q: Q) -> [f64; 4] {
    [q.x, q.z, -q.y, q.w]
}

#[derive(Default)]
pub(crate) struct Buffer {
    pub(crate) views: Vec<Value>,
    pub(crate) accessors: Vec<Value>,
    bin: Vec<u8>,
}

/// glTF reserves the all-ones triangle index for primitive restart. A draw with
/// 65535 vertices still fits, as its last index is 65534. Use the same width for
/// its sparse shape rows, even when only a few low-numbered points happen to move.
pub(crate) fn element_bytes(indices: &[u32], vertices: usize) -> (u32, Vec<u8>) {
    debug_assert!(indices.iter().all(|&i| (i as usize) < vertices));
    if u16::try_from(vertices).is_ok() {
        let short = indices.iter().flat_map(|&i| (i as u16).to_le_bytes());
        (5123, short.collect())
    } else {
        (5125, indices.iter().flat_map(|i| i.to_le_bytes()).collect())
    }
}

fn pad(bytes: &mut Vec<u8>, byte: u8) {
    while !bytes.len().is_multiple_of(4) {
        bytes.push(byte);
    }
}

impl Buffer {
    pub(crate) fn blob(&mut self, bytes: &[u8]) -> usize {
        pad(&mut self.bin, 0);
        let index = self.views.len();
        self.views
            .push(json!({"buffer":0,"byteOffset":self.bin.len(),"byteLength":bytes.len()}));
        self.bin.extend_from_slice(bytes);
        index
    }

    pub(crate) fn write(
        &mut self,
        raw: &[u8],
        kind: &str,
        component: u32,
        count: usize,
        target: Option<u32>,
    ) -> usize {
        pad(&mut self.bin, 0);
        let mut view = json!({"buffer":0,"byteOffset":self.bin.len(),"byteLength":raw.len()});
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        self.views.push(view);
        self.bin.extend_from_slice(raw);
        self.accessors.push(json!({"bufferView":self.views.len()-1,"componentType":component,"count":count,"type":kind}));
        self.accessors.len() - 1
    }

    /// Shares in 0..1 as normalized 16-bit integers, padded to four components.
    pub(crate) fn shares(&mut self, values: impl IntoIterator<Item = [f64; 4]>) -> usize {
        let bytes: Vec<u8> = values
            .into_iter()
            .flatten()
            .flat_map(|x| ((x.clamp(0., 1.) * 65535.).round() as u16).to_le_bytes())
            .collect();
        let i = self.write(&bytes, "VEC4", 5123, bytes.len() / 8, Some(34962));
        self.accessors[i]["normalized"] = json!(true);
        i
    }

    pub(crate) fn floats<const N: usize>(
        &mut self,
        values: impl IntoIterator<Item = [f64; N]>,
        kind: &str,
        vertex: bool,
        extents: bool,
    ) -> usize {
        let mut min = [f32::INFINITY; N];
        let mut max = [f32::NEG_INFINITY; N];
        let mut bytes = Vec::new();
        for v in values {
            for (i, value) in v.iter().enumerate() {
                let x = *value as f32;
                min[i] = min[i].min(x);
                max[i] = max[i].max(x);
                bytes.extend_from_slice(&x.to_le_bytes());
            }
        }
        let i = self.write(
            &bytes,
            kind,
            5126,
            bytes.len() / 4 / N,
            vertex.then_some(34962),
        );
        if extents {
            self.accessors[i]["min"] = json!(min.as_slice());
            self.accessors[i]["max"] = json!(max.as_slice());
        }
        i
    }

    pub(crate) fn pack(mut self, mut doc: Value) -> Result<Vec<u8>> {
        doc["buffers"] = json!([{"byteLength":self.bin.len()}]);
        doc["bufferViews"] = Value::Array(self.views);
        doc["accessors"] = Value::Array(self.accessors);
        doc["asset"]["extras"]["program"] = json!(crate::program());
        let mut data = serde_json::to_vec(&doc).map_err(Error::json)?;
        pad(&mut data, b' ');
        pad(&mut self.bin, 0);
        let len = 28 + data.len() + self.bin.len();
        if len > u32::MAX as usize {
            return Err(Error::new(
                "too_large",
                "glTF exceeds the GLB size limit",
                "Export a smaller clip.",
            ));
        }
        let mut out = Vec::with_capacity(len);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(len as u32).to_le_bytes());
        for (kind, chunk) in [(b"JSON", &data), (b"BIN\0", &self.bin)] {
            out.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(chunk);
        }
        Ok(out)
    }
}

impl Body {
    pub fn posed_glb(&self, frame: &Frame) -> Result<Vec<u8>> {
        self.glb(
            &[Sample {
                time_s: 0.,
                frame: frame.clone(),
            }],
            Weights::Four,
        )
    }

    pub fn glb(&self, samples: &[Sample], weights: Weights) -> Result<Vec<u8>> {
        self.glb_with_sole_motion(samples, weights)
            .map(|(bytes, _)| bytes)
    }

    /// Export a body and return the same playback estimate stored in
    /// `asset.extras.soleMotion`. A static pose has no playback measurements.
    /// This follows material points at keys and half steps before f32 packing.
    pub fn glb_with_sole_motion(
        &self,
        samples: &[Sample],
        weights: Weights,
    ) -> Result<(Vec<u8>, Option<Value>)> {
        self.export_body(samples, weights, None)
    }

    /// Request a fixed two-sole hold on the packed surface. Check the entire
    /// delivered path before returning bytes. This only checks geometry.
    pub fn glb_with_verified_soles(
        &self,
        samples: &[Sample],
        weights: Weights,
        mut checkpoint: impl FnMut() -> Result<()>,
    ) -> Result<(Vec<u8>, Option<Value>)> {
        self.export_body(samples, weights, Some(&mut checkpoint))
    }

    fn export_body(
        &self,
        samples: &[Sample],
        weights: Weights,
        verify: Option<&mut dyn FnMut() -> Result<()>>,
    ) -> Result<(Vec<u8>, Option<Value>)> {
        validate_samples(self, samples)?;
        if verify.is_some() && samples.len() < 2 {
            return Err(Error::new(
                "invalid_clip",
                "A sole hold requires at least one playback interval",
                "Export a motion with at least two keys.",
            ));
        }
        let mut data = Buffer::default();
        let mut attributes = json!({});
        attributes["POSITION"] =
            json!(data.floats(self.vertices.iter().copied().map(y_up), "VEC3", true, true));
        attributes["NORMAL"] = json!(data.floats(
            self.rest_normals().into_iter().map(y_up),
            "VEC3",
            true,
            false
        ));
        let groups = if weights == Weights::Four { 1 } else { 3 };
        for group in 0..groups {
            let mut joints = Vec::with_capacity(self.vertices.len() * 4);
            let mut ws = Vec::with_capacity(self.vertices.len());
            for binding in self.skin() {
                let (j, w) = match weights {
                    Weights::Four => binding.compact(),
                    Weights::All => binding.full_group(group),
                };
                joints.extend_from_slice(&j);
                ws.push(w);
            }
            attributes[format!("JOINTS_{group}")] =
                json!(data.write(&joints, "VEC4", 5121, self.vertices.len(), Some(34962)));
            attributes[format!("WEIGHTS_{group}")] = json!(data.floats(ws, "VEC4", true, false));
        }
        let idx: Vec<_> = self
            .triangles()
            .iter()
            .flatten()
            .flat_map(|i| i.to_le_bytes())
            .collect();
        let faces = data.write(&idx, "SCALAR", 5125, idx.len() / 4, Some(34963));
        let inverse_binds = self.inverse_binds(&mut data);
        let mut nodes = joint_nodes(self, &samples[0].frame);
        nodes.push(json!({"name":"FrankenPeople / surface","mesh":0,"skin":0}));
        let meshes = vec![
            json!({"name":"Fitted surface","primitives":[{"attributes":attributes,"indices":faces,"material":0}]}),
        ];
        let materials = vec![study_material()];
        let mut doc = json!({
            "asset":{"version":"2.0","generator":"FrankenPeople","extras":{
                "id":self.person().id, "model":self.report().model,
                "shapeBasis":self.report().basis_sha256,"weights":if groups==1{"rigid_four_normalized"}else{"all_nine"},
                "source":"FrankenPeople / native Sculta authored sections", "motion":"kinematic",
                "appearance":self.appearance
            }},
            "scene":0,"scenes":[{"nodes":[0,JOINTS]}],
            "nodes":nodes,
            "skins":[{"name":"Fitted rig","inverseBindMatrices":inverse_binds,"skeleton":0,"joints":(0..JOINTS).collect::<Vec<_>>()}],
            "meshes":meshes,"materials":materials
        });
        crate::add_playback(&mut doc["asset"]["extras"], samples)?;
        if samples.len() > 1 {
            doc["animations"] = json!([animation(&mut data, samples)]);
        }
        self.write_flexion(&mut data, &mut doc, samples);
        let motion = if samples.len() > 1 {
            let mut report = support::measure(self, samples, weights);
            report["delivery"] = if let Some(checkpoint) = verify {
                hold::verify(self, &data, &doc, samples, weights, checkpoint)?
            } else {
                json!({"status":"unverified"})
            };
            doc["asset"]["extras"]["soleMotion"] = report.clone();
            Some(report)
        } else {
            None
        };
        Ok((data.pack(doc)?, motion))
    }
}

pub(crate) fn validate_times(samples: &[Sample]) -> Result<()> {
    if samples.is_empty()
        || samples.len() > MAX_SAMPLES
        || samples[0].time_s != 0.
        || samples
            .iter()
            .any(|s| !s.time_s.is_finite() || s.time_s > 120.)
        || samples
            .windows(2)
            .any(|k| k[0].time_s as f32 >= k[1].time_s as f32)
    {
        return Err(Error::new(
            "invalid_clip",
            "Sample times cannot be represented by this exporter",
            "Use an ordered clip beginning at 0 and ending within 120 seconds.",
        ));
    }
    Ok(())
}

pub(crate) fn validate_samples(body: &Body, samples: &[Sample]) -> Result<()> {
    validate_times(samples)?;
    for sample in samples {
        sample.frame.check(body)?;
    }
    Ok(())
}

pub(crate) fn joint_nodes(b: &Body, start: &Frame) -> Vec<Value> {
    let mut children = vec![Vec::new(); JOINTS];
    for (i, j) in b.joints.iter().enumerate() {
        if let Some(p) = j.parent {
            children[p].push(i);
        }
    }
    b.joints.iter().enumerate().map(|(i,j)|{
        let offset=start.local_translation(b,i);
        let mut node=json!({"name":j.name,"translation":y_up(offset),"rotation":orientation(start.local[i])});
        if !children[i].is_empty(){node["children"]=json!(children[i]);}
        node
    }).collect()
}

/// Add a channel beside those of the joints. All of them share a single time grid.
pub(crate) fn extra_channel(doc: &mut Value, node: usize, path: &str, output: usize) {
    let motion = &mut doc["animations"][0];
    let time = motion["samplers"][0]["input"].clone();
    let samplers = motion["samplers"].as_array_mut().expect("joint samplers");
    let index = samplers.len();
    samplers.push(json!({"input":time,"output":output,"interpolation":"LINEAR"}));
    motion["channels"]
        .as_array_mut()
        .expect("joint channels")
        .push(json!({"sampler":index,"target":{"node":node,"path":path}}));
}

pub(crate) fn animation(data: &mut Buffer, samples: &[Sample]) -> Value {
    let time = data.floats(samples.iter().map(|s| [s.time_s]), "SCALAR", false, true);
    let mut channels = Vec::new();
    let mut samplers = Vec::new();
    let mut add = |node: usize, path: &str, output: usize| {
        channels.push(json!({"sampler":samplers.len(),"target":{"node":node,"path":path}}));
        samplers.push(json!({"input":time,"output":output,"interpolation":"LINEAR"}));
    };
    add(
        0,
        "translation",
        data.floats(
            samples.iter().map(|s| y_up(s.frame.heads[0])),
            "VEC3",
            false,
            false,
        ),
    );
    for i in 0..JOINTS {
        let mut prev = samples[0].frame.local[i];
        if samples.iter().all(|s| s.frame.local[i] == prev) {
            continue;
        }
        let mut keys = Vec::with_capacity(samples.len());
        for sample in samples {
            let mut current = sample.frame.local[i];
            if prev.dot(&current) < 0. {
                current = Q::new(-current.x, -current.y, -current.z, -current.w);
            }
            keys.push(orientation(current));
            prev = current;
        }
        add(i, "rotation", data.floats(keys, "VEC4", false, false));
    }
    json!({"name":"Motion","samplers":samplers,"channels":channels})
}

impl Body {
    pub(crate) fn inverse_binds(&self, data: &mut Buffer) -> usize {
        data.floats(
            self.joints.iter().map(|j| {
                let [x, y, z] = y_up(j.head_m);
                [
                    1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., -x, -y, -z, 1.,
                ]
            }),
            "MAT4",
            false,
            false,
        )
    }
}
