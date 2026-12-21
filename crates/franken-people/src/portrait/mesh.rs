use super::{
    pack::Part,
    pigment::{Skin, Surface, uv},
};
use crate::{
    Body, Point,
    basis::Region,
    gltf::{Buffer, y_up},
    math::{add, cross, dot, length, mul, sub, unit},
};
use serde_json::{Value, json};

pub(super) fn normals(v: &[Point], faces: &[[u32; 3]]) -> Vec<Point> {
    let mut n = vec![[0.; 3]; v.len()];
    for f in faces {
        let [i, j, k] = f.map(|i| i as usize);
        let norm = cross(sub(v[j], v[i]), sub(v[k], v[i]));
        for a in [i, j, k] {
            n[a] = add(n[a], norm);
        }
    }
    n.into_iter().map(unit).collect()
}

/// Per-vertex tangent with the glTF handedness sign. UVs are in the rest chart.
fn tangents(v: &[Point], n: &[Point], coords: &[[f64; 2]], faces: &[[u32; 3]]) -> Vec<[f64; 4]> {
    let mut ta = vec![[0.; 3]; v.len()];
    let mut ba = ta.clone();
    for f in faces {
        let [i, j, k] = f.map(|i| i as usize);
        let (a, b) = (sub(v[j], v[i]), sub(v[k], v[i]));
        let uv = |j: usize| {
            let du = coords[j][0] - coords[i][0];
            [du - 16. * (du / 16.).round(), coords[j][1] - coords[i][1]]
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

pub(super) fn primitive(body: &Body, part: &Part, skin: &Skin, data: &mut Buffer) -> Value {
    let kind = Surface::for_name(&part.name);
    let mapped: Vec<_> = part
        .rest_mm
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
        .collect();
    let ns = normals(&mapped, &part.faces);
    let mut attr = json!({
        "POSITION":data.floats(mapped.iter().map(|&p|y_up(mul(p,0.001))),"VEC3",true,true),
        "NORMAL":data.floats(ns.iter().copied().map(y_up),"VEC3",true,false),
        "JOINTS_0":data.write(&part.joints,"VEC4",5121,mapped.len(),Some(34962)),
        "WEIGHTS_0":data.floats(part.weights.iter().copied(),"VEC4",true,false),
    });
    if kind.material() <= 1 {
        let colors = part.rest_mm.iter().map(|&p| skin.at(kind, p));
        attr["COLOR_0"] = json!(data.floats(colors, "VEC3", true, false));
        let coords: Vec<_> = part.rest_mm.iter().map(|&p| uv(kind, p)).collect();
        if kind.material() == 0 {
            let tangents = tangents(&mapped, &ns, &coords, &part.faces);
            attr["TANGENT"] = json!(data.floats(tangents, "VEC4", true, false));
        }
        attr["TEXCOORD_0"] = json!(data.floats(coords, "VEC2", true, false));
    }
    let indices: Vec<_> = part
        .faces
        .iter()
        .flatten()
        .flat_map(|i| i.to_le_bytes())
        .collect();
    let idx = data.write(&indices, "SCALAR", 5125, indices.len() / 4, Some(34963));
    json!({"attributes":attr,"indices":idx,"material":kind.material(),"extras":{"part":part.name}})
}
