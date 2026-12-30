//! Decode the surface writer's own tightly packed accessors before publication.
//! Only the layout we can bound is supported. This is not a general GLB importer.
use super::{BAND_M, Joint, Rig, Site, Term};
use crate::{
    Body, JOINTS, Sample,
    gltf::{Buffer, Weights, y_up},
    math::{add, length, sub},
};
use serde_json::Value;

fn index(n: &Value) -> Option<usize> {
    usize::try_from(n.as_u64()?).ok()
}

fn view<'a>(data: &'a Buffer, field: &Value) -> Option<&'a [u8]> {
    let v = data.views.get(index(&field["bufferView"])?)?;
    if v["buffer"] != 0 || v.get("byteStride").is_some() || field.get("byteOffset").is_some() {
        return None;
    }
    let start = index(&v["byteOffset"])?;
    let end = start.checked_add(index(&v["byteLength"])?)?;
    data.bin.get(start..end)
}

fn dense<'a>(
    data: &'a Buffer,
    id: &Value,
    kind: &str,
    component: u32,
    count: usize,
) -> Option<&'a [u8]> {
    let a = data.accessors.get(index(id)?)?;
    if a["type"] != kind
        || a["componentType"] != component
        || a["count"] != count
        || a.get("sparse").is_some()
        || a.get("normalized").is_some()
    {
        return None;
    }
    view(data, a)
}

fn floats<const N: usize>(bytes: &[u8]) -> Option<[f64; N]> {
    let mut out = [0.; N];
    for (dst, &word) in out.iter_mut().zip(bytes.as_chunks::<4>().0) {
        *dst = f64::from(f32::from_le_bytes(word));
    }
    (bytes.len() == 4 * N && out.iter().all(|v| v.is_finite())).then_some(out)
}

fn rows<const N: usize>(
    data: &Buffer,
    id: &Value,
    kind: &str,
    count: usize,
) -> Option<Vec<[f64; N]>> {
    let bytes = dense(data, id, kind, 5126, count)?;
    if bytes.len() != 4 * N * count {
        return None;
    }
    bytes.chunks_exact(4 * N).map(floats).collect()
}

// Sparse position corrections are allowed elsewhere. A single moving sole
// vertex invalidates the fixed-lever argument for the entire request.
fn fixed(data: &Buffer, id: &Value, sole: &[bool]) -> Option<()> {
    let a = data.accessors.get(index(id)?)?;
    if a.get("bufferView").is_some()
        || a["type"] != "VEC3"
        || a["componentType"] != 5126
        || a["count"] != sole.len()
    {
        return None;
    }
    let sparse = &a["sparse"];
    let ids = &sparse["indices"];
    let width = match ids["componentType"].as_u64()? {
        5123 => 2,
        5125 => 4,
        _ => return None,
    };
    let count = index(&sparse["count"])?;
    let indices = view(data, ids)?;
    let values = view(data, &sparse["values"])?;
    if count == 0
        || count > sole.len()
        || indices.len() != width * count
        || values.len() != 12 * count
    {
        return None;
    }
    for (word, value) in indices.chunks_exact(width).zip(values.as_chunks::<12>().0) {
        let mut bytes = [0; 4];
        bytes[..width].copy_from_slice(word);
        if *sole.get(u32::from_le_bytes(bytes) as usize)? && floats::<3>(value)? != [0.; 3] {
            return None;
        }
    }
    Some(())
}

fn unit(q: &[f64; 4]) -> bool {
    (q.iter().map(|v| v * v).sum::<f64>().sqrt() - 1.).abs() < 1e-6
}

impl Rig {
    pub(super) fn read(
        body: &Body,
        data: &Buffer,
        doc: &Value,
        samples: &[Sample],
        weights: Weights,
    ) -> Option<Self> {
        let n = samples.len();
        if n < 2 {
            return None;
        }
        let skin = &doc["skins"][0];
        if skin["skeleton"] != 0
            || skin["joints"]
                .as_array()?
                .iter()
                .enumerate()
                .any(|(i, j)| j != i)
            || skin["joints"].as_array()?.len() != JOINTS
        {
            return None;
        }
        let binds = rows::<16>(data, &skin["inverseBindMatrices"], "MAT4", JOINTS)?;
        let mut joints = Vec::with_capacity(JOINTS);
        let mut parents = [None; JOINTS];
        for (i, b) in binds.iter().enumerate() {
            let node = &doc["nodes"][i];
            if node.get("scale").is_some()
                || node.get("matrix").is_some()
                || b[..12] != [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.]
                || b[15] != 1.
                || parents[i] != body.joints[i].parent
            {
                return None;
            }
            if let Some(children) = node.get("children") {
                for child in children.as_array()? {
                    let j = index(child)?;
                    if j <= i || parents.get_mut(j)?.replace(i).is_some() {
                        return None;
                    }
                }
            }
            let rest = serde_json::from_value(node["rotation"].clone()).ok()?;
            if !unit(&rest) {
                return None;
            }
            joints.push(Joint {
                parent: parents[i],
                offset: serde_json::from_value(node["translation"].clone()).ok()?,
                bind: [b[12], b[13], b[14]],
                radius: -1.,
                rest,
                keys: None,
            });
        }

        let motion = &doc["animations"][0];
        let clock = &motion["samplers"][0]["input"];
        let times: Vec<_> = rows::<1>(data, clock, "SCALAR", n)?
            .into_iter()
            .flatten()
            .collect();
        if times[0] != 0. || times.windows(2).any(|t| t[0] >= t[1]) {
            return None;
        }
        let mut root = None;
        for channel in motion["channels"].as_array()? {
            let target = &channel["target"];
            let sampler = &motion["samplers"][index(&channel["sampler"])?];
            if sampler["interpolation"] != "LINEAR" || sampler.get("input")? != clock {
                return None;
            }
            let output = &sampler["output"];
            match (index(&target["node"])?, target["path"].as_str()?) {
                (0, "translation") if root.is_none() => {
                    root = Some(rows::<3>(data, output, "VEC3", n)?)
                }
                (i, "rotation") => {
                    let joint = joints.get_mut(i)?;
                    let keys = rows::<4>(data, output, "VEC4", n)?;
                    if !keys.iter().all(unit) || joint.keys.replace(keys).is_some() {
                        return None;
                    }
                }
                (JOINTS, "weights") => (), // Checked against the sparse targets below.
                _ => return None,
            }
        }
        let root = root?;
        let mut rig = Self {
            joints,
            times,
            root,
            soles: [Vec::new(), Vec::new()],
            weight_sum: 0.,
            position_error: 0.,
        };
        rig.read_sites(body, data, &doc["meshes"][0]["primitives"][0], weights)?;
        Some(rig)
    }

    fn read_sites(
        &mut self,
        body: &Body,
        data: &Buffer,
        primitive: &Value,
        weights: Weights,
    ) -> Option<()> {
        let attributes = &primitive["attributes"];
        let n = body.vertices().len();
        let positions = dense(data, &attributes["POSITION"], "VEC3", 5126, n)?;
        if positions.len() != 12 * n {
            return None;
        }
        let groups = if weights == Weights::Four { 1 } else { 3 };
        let influence_fields = attributes
            .as_object()?
            .keys()
            .filter(|key| key.starts_with("JOINTS_") || key.starts_with("WEIGHTS_"))
            .count();
        if influence_fields != 2 * groups {
            return None;
        }
        let mut shares = Vec::new();
        for g in 0..groups {
            let ids = dense(data, &attributes[format!("JOINTS_{g}")], "VEC4", 5121, n)?;
            let ws = dense(data, &attributes[format!("WEIGHTS_{g}")], "VEC4", 5126, n)?;
            if ids.len() != 4 * n || ws.len() != 16 * n {
                return None;
            }
            shares.push((ids, ws));
        }
        let mut sole = vec![false; n];
        for (i, bytes) in positions.as_chunks::<12>().0.iter().enumerate() {
            let p = floats::<3>(bytes)?;
            if p[1] >= BAND_M || p[0] == 0. {
                continue;
            }
            sole[i] = true;
            let mut site = Site {
                vertex: i,
                terms: Vec::new(),
            };
            let mut total = 0.;
            let mut rounding = 0.;
            for &(ids, ws) in &shares {
                let w = floats::<4>(&ws[16 * i..16 * i + 16])?;
                for (&id, weight) in ids[4 * i..4 * i + 4].iter().zip(w) {
                    let j = usize::from(id);
                    let joint = self.joints.get_mut(j)?;
                    if weight < 0. {
                        return None;
                    }
                    if weight == 0. {
                        continue;
                    }
                    let arm = add(p, joint.bind);
                    let exact = y_up(sub(body.vertices()[i], body.joints[j].head_m));
                    rounding += weight * length(sub(arm, exact));
                    joint.radius = joint.radius.max(length(arm));
                    site.terms.push(Term {
                        joint: j,
                        arm,
                        weight,
                    });
                    total += weight;
                }
            }
            if (total - 1.).abs() >= 1e-6 {
                return None;
            }
            self.position_error = self.position_error.max(rounding);
            self.weight_sum = self.weight_sum.max(total);
            self.soles[usize::from(p[0] < 0.)].push(site);
        }
        if let Some(targets) = primitive.get("targets") {
            for target in targets.as_array()? {
                fixed(data, &target["POSITION"], &sole)?;
            }
        }
        self.soles.iter().all(|s| !s.is_empty()).then_some(())
    }
}
