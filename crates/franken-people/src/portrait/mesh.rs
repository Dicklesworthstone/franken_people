use super::{
    hair::Growth,
    pack::Part,
    pigment::{Skin, Surface, WRAPS, uv},
};
use crate::{
    Body, Point,
    basis::Region,
    gltf::{Buffer, y_up},
    math::{add, cross, dot, length, mul, normals, sub, unit},
};
use serde_json::{Value, json};

/// Per-vertex tangent with the glTF handedness sign. UVs are in the rest chart.
fn tangents(v: &[Point], n: &[Point], coords: &[[f64; 2]], faces: &[[u32; 3]]) -> Vec<[f64; 4]> {
    let mut ta = vec![[0.; 3]; v.len()];
    let mut ba = ta.clone();
    for f in faces {
        let [i, j, k] = f.map(|i| i as usize);
        let (a, b) = (sub(v[j], v[i]), sub(v[k], v[i]));
        let uv = |j: usize| {
            let du = coords[j][0] - coords[i][0];
            [
                du - WRAPS * (du / WRAPS).round(),
                coords[j][1] - coords[i][1],
            ]
        };
        let ([s, t], [u, w]) = (uv(j), uv(k));
        let det = s * w - t * u;
        if det.abs() < 1e-9 {
            continue;
        }
        let tx = mul(sub(mul(a, w), mul(b, t)), 1. / det);
        let ty = mul(sub(mul(b, s), mul(a, u)), 1. / det);
        for p in [i, j, k] {
            ta[p] = add(ta[p], tx);
            ba[p] = add(ba[p], ty);
        }
    }
    n.iter()
        .enumerate()
        .map(|(i, &normal)| {
            let mut t = unit(sub(ta[i], mul(normal, dot(ta[i], normal))));
            if length(t) < 0.5 {
                let seed = if normal[2].abs() < 0.9 {
                    [0., 0., 1.]
                } else {
                    [1., 0., 0.]
                };
                t = unit(cross(seed, normal));
            }
            let s = if dot(cross(normal, t), ba[i]) < 0. {
                -1.
            } else {
                1.
            };
            let [x, y, z] = y_up(t);
            [x, y, z, s]
        })
        .collect()
}

/// Sampler wrapping happens *after* interpolation. Duplicate only the
/// texture seam, sharing the source vertex's exact normal, tangent and rig.
fn chart(part: &Part, kind: Surface) -> (Vec<usize>, Vec<[f64; 2]>, Vec<u8>) {
    let mut sources: Vec<_> = (0..part.rest_mm.len()).collect();
    let mut coords: Vec<_> = part.rest_mm.iter().map(|&p| uv(kind, p)).collect();
    let mut indices = Vec::with_capacity(part.faces.len() * 12);
    let mut copies = std::collections::BTreeMap::new();
    for tri in &part.faces {
        let start = coords[tri[0] as usize][0];
        for &index in tri {
            let i = index as usize;
            let [u, v] = coords[i];
            let lift = ((start - u) / WRAPS).round() as i32;
            let output = if kind == Surface::Face && lift != 0 {
                *copies.entry((index, lift)).or_insert_with(|| {
                    let new = sources.len() as u32;
                    sources.push(i);
                    coords.push([u + WRAPS * f64::from(lift), v]);
                    new
                })
            } else {
                index
            };
            indices.extend(output.to_le_bytes());
        }
    }
    (sources, coords, indices)
}

/// The part on this body's own head, in millimetres.
pub(super) fn fitted(body: &Body, part: &Part) -> Vec<Point> {
    part.rest_mm
        .iter()
        .map(|&p| {
            let region = if p[2] < 1567. {
                Region::Body
            } else {
                Region::Head
            };
            let v = body.shape.map(region, mul(p, 0.001));
            mul(v, 1000.)
        })
        .collect()
}

pub(super) fn primitives<'a>(
    body: &Body,
    part: &'a Part,
    skin: &Skin,
    growth: &Growth,
    data: &mut Buffer,
) -> Vec<(&'a str, Value)> {
    let primary = &part.sections[0];
    let kind = Surface::for_name(&primary.name);
    let mapped = fitted(body, part);
    let ns = normals(&mapped, &part.faces);
    let (sources, coords, indices) = chart(part, kind);
    let mut joints = Vec::with_capacity(sources.len() * 4);
    for &i in &sources {
        joints.extend_from_slice(&part.joints[i * 4..i * 4 + 4]);
    }
    let mut attr = json!({
        "POSITION":data.floats(sources.iter().map(|&i|y_up(mul(mapped[i],0.001))),"VEC3",true,true),
        "NORMAL":data.floats(sources.iter().map(|&i|y_up(ns[i])),"VEC3",true,false),
        "JOINTS_0":data.write(&joints,"VEC4",5121,sources.len(),Some(34962)),
        "WEIGHTS_0":data.floats(sources.iter().map(|&i|part.weights[i]),"VEC4",true,false),
    });
    if !matches!(kind, Surface::Caruncle | Surface::Tear) {
        // The ears follow the skull in this mesh and grow no hair.
        let skull = primary.vertices;
        let colors = sources.iter().map(|&i| {
            let p = part.rest_mm[i];
            let colour = skin.at(kind, p, part.landmarks[i]);
            if kind == Surface::Face && i < skull {
                growth.tint(colour, p)
            } else {
                colour
            }
        });
        attr["COLOR_0"] = json!(data.floats(colors, "VEC3", true, false));
        if kind == Surface::Face {
            let tangents = tangents(&mapped, &ns, &coords, &part.faces);
            attr["TANGENT"] =
                json!(data.floats(sources.iter().map(|&i| tangents[i]), "VEC4", true, false));
        }
        if matches!(kind, Surface::Face | Surface::Globe) {
            attr["TEXCOORD_0"] = json!(data.floats(coords, "VEC2", true, false));
        }
    }
    // Keep the face and both ears independently addressable in glTF while
    // sharing the full normal, tangent, colour and rig attributes at each join.
    let mut offset = 0;
    let mut draws = Vec::with_capacity(part.sections.len());
    for s in &part.sections {
        let end = offset + s.triangles * 12;
        let idx = data.write(
            &indices[offset..end],
            "SCALAR",
            5125,
            s.triangles * 3,
            Some(34963),
        );
        let primitive = json!({
            "attributes": attr, "indices": idx, "material": kind.material(),
            "extras": {"part": s.name}
        });
        draws.push((s.name.as_str(), primitive));
        offset = end;
    }
    draws
}
