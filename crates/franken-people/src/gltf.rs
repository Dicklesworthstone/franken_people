//! Self-contained glTF 2.0 binary with a real joint hierarchy and inverse binds.
use crate::{
    Body, Error, Frame, JOINTS, MAX_SAMPLES, Point, Result, Sample,
    math::{Q, normals, sub},
};
use serde_json::{Value, json};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Weights {
    /// Widely supported skin profile. Keep four largest influences and renormalize.
    #[default]
    Four,
    /// Exact source influence count across JOINTS_0..2. Requires a compatible viewer.
    All,
}

pub(crate) fn y_up([x, y, z]: Point) -> Point {
    [x, z, -y]
}
fn orientation(q: Q) -> [f64; 4] {
    [q.x, q.z, -q.y, q.w]
}

#[derive(Default)]
pub(crate) struct Buffer {
    pub(crate) views: Vec<Value>,
    pub(crate) accessors: Vec<Value>,
    bin: Vec<u8>,
}

fn pad(bytes: &mut Vec<u8>, byte: u8) {
    while !bytes.len().is_multiple_of(4) {
        bytes.push(byte);
    }
}

impl Buffer {
    fn image(&mut self, png: &[u8]) -> Value {
        pad(&mut self.bin, 0);
        let i = self.views.len();
        self.views
            .push(json!({"buffer":0,"byteOffset":self.bin.len(),"byteLength":png.len()}));
        self.bin.extend_from_slice(png);
        json!({"bufferView":i,"mimeType":"image/png"})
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
        validate_samples(self, samples)?;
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
        attributes["TEXCOORD_0"] = json!(data.floats(self.suit_uv(), "VEC2", true, false));
        attributes["COLOR_0"] = json!(data.floats(self.modulation(), "VEC3", true, false));
        let groups = if weights == Weights::Four { 1 } else { 3 };
        for group in 0..groups {
            let mut joints = Vec::with_capacity(self.vertices.len() * 4);
            let mut ws = Vec::with_capacity(self.vertices.len());
            for binding in self.skin() {
                let sum = binding.weights[..(4 * groups).min(9)].iter().sum::<f64>();
                let mut w = [0.; 4];
                for (lane, slot) in w.iter_mut().enumerate() {
                    let i = 4 * group + lane;
                    let j = if i < 9 && binding.weights[i] > 0. {
                        *slot = binding.weights[i] / sum;
                        binding.joints[i]
                    } else {
                        0
                    };
                    joints.push(j);
                }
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
        let faces = data.write(&idx, "SCALAR", 5123, idx.len() / 2, Some(34963));
        let inverse_binds = self.inverse_binds(&mut data);
        let mut nodes = joint_nodes(self, &samples[0].frame);
        nodes.push(json!({"name":"FrankenPeople / practice suit","mesh":0,"skin":0}));
        let mut meshes = vec![
            json!({"name":"Fitted surface","primitives":[{"attributes":attributes,"indices":faces,"material":0}]}),
        ];
        let mut images = vec![data.image(&self.appearance.suit_texture()?)];
        let mut materials = vec![json!({"name":"Matte study suit","pbrMetallicRoughness":{
            "baseColorTexture":{"index":0},"metallicFactor":0.,"roughnessFactor":0.78},"doubleSided":true})];
        for part in self.head_parts()? {
            let pos = data.floats(part.vertices.iter().copied().map(y_up), "VEC3", true, true);
            let ns = data.floats(
                normals(&part.vertices, part.faces).into_iter().map(y_up),
                "VEC3",
                true,
                false,
            );
            let uv = data.floats(part.uv, "VEC2", true, false);
            let raw = part
                .faces
                .iter()
                .flatten()
                .flat_map(|i| i.to_le_bytes())
                .collect::<Vec<_>>();
            let idx = data.write(&raw, "SCALAR", 5123, raw.len() / 2, Some(34963));
            let mesh = meshes.len();
            meshes.push(json!({"name":part.name,"primitives":[{"attributes":{"POSITION":pos,"NORMAL":ns,"TEXCOORD_0":uv},"indices":idx,"material":mesh}]}));
            images.push(data.image(part.texture));
            let tint = match part.name {
                "bob02" | "ponytail01" => [0.14, 0.067, 0.037, 1.],
                "short01" => [0.53, 0.41, 0.35, 1.],
                _ => [1.; 4],
            };
            materials.push(json!({"name":part.name,"doubleSided":true,"alphaMode":"MASK","alphaCutoff":0.28,
                "pbrMetallicRoughness":{"baseColorTexture":{"index":mesh},"baseColorFactor":tint,"metallicFactor":0.,"roughnessFactor":0.86}}));
            let id = nodes.len();
            nodes[103]["children"]
                .as_array_mut()
                .expect("head has facial children")
                .push(json!(id));
            nodes.push(json!({"name":part.name,"mesh":mesh}));
        }
        let textures = (0..images.len())
            .map(|source| json!({"source":source,"sampler":0}))
            .collect::<Vec<_>>();
        let mut doc = json!({
            "asset":{"version":"2.0","generator":"FrankenPeople","extras":{
                "id":self.person().id, "model":self.report().model,
                "shapeBasis":self.report().basis_sha256,"weights":if groups==1{"top_four_normalized"}else{"all_nine"},
                "source":"Anny default / MPFB2 and MakeHuman system assets (CC0)", "motion":"kinematic",
                "appearance":self.appearance
            }},
            "scene":0,"scenes":[{"nodes":[0,JOINTS]}],
            "nodes":nodes,
            "skins":[{"name":"Fitted rig","inverseBindMatrices":inverse_binds,"skeleton":0,"joints":(0..JOINTS).collect::<Vec<_>>()}],
            "meshes":meshes,"materials":materials,"images":images,"textures":textures,
            "samplers":[{"wrapS":33071,"wrapT":33071,"minFilter":9987,"magFilter":9729}]
        });
        if samples.len() > 1 {
            doc["animations"] = json!([animation(&mut data, samples)]);
        }
        data.pack(doc)
    }
}

pub(crate) fn validate_samples(body: &Body, samples: &[Sample]) -> Result<()> {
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
        let offset=match j.parent {Some(p)=>sub(j.head_m,b.joints[p].head_m),None=>start.heads[0]};
        let mut node=json!({"name":j.name,"translation":y_up(offset),"rotation":orientation(start.local[i])});
        if !children[i].is_empty(){node["children"]=json!(children[i]);}
        node
    }).collect()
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
