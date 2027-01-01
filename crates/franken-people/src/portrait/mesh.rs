use super::{
    atlas::Sheet,
    express::{Acting, Bend, Shapes},
    hair::Growth,
    pack::Part,
    person::{Weld, drawn},
    pigment::{Skin, Surface, WRAPS, uv},
};
use crate::{
    Body, Point,
    basis::Region,
    face::MOUTH_CORNER_MM,
    gltf::{Buffer, element_bytes, y_up},
    math::{add, cross, dot, length, mul, normals, sub, unit},
};
use serde_json::{Value, json};
use std::borrow::Cow;

/// Per-vertex tangent with the glTF handedness sign. UVs are in the rest chart.
pub(super) fn tangents(
    v: &[Point],
    n: &[Point],
    coords: &[[f64; 2]],
    faces: &[[u32; 3]],
) -> Vec<[f64; 4]> {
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
            // glTF counts v down the image, and the green of a normal map points up it.
            let s = if dot(cross(normal, t), ba[i]) < 0. {
                1.
            } else {
                -1.
            };
            let [x, y, z] = y_up(t);
            [x, y, z, s]
        })
        .collect()
}

/// Sampler wrapping happens *after* interpolation. Duplicate only the
/// texture seam, sharing the source vertex's exact normal, tangent and rig.
fn chart(part: &Part, kind: Surface) -> (Vec<usize>, Vec<[f64; 2]>, Vec<[u32; 3]>) {
    let mut sources: Vec<_> = (0..part.rest_mm.len()).collect();
    let mut coords: Vec<_> = part.rest_mm.iter().map(|&p| uv(kind, p)).collect();
    let mut faces = Vec::with_capacity(part.faces.len());
    let mut copies = std::collections::BTreeMap::new();
    for tri in &part.faces {
        let start = coords[tri[0] as usize][0];
        faces.push(tri.map(|index| {
            let i = index as usize;
            let [u, v] = coords[i];
            let lift = ((start - u) / WRAPS).round() as i32;
            if kind == Surface::Face && lift != 0 {
                *copies.entry((index, lift)).or_insert_with(|| {
                    let new = sources.len() as u32;
                    sources.push(i);
                    coords.push([u + WRAPS * f64::from(lift), v]);
                    new
                })
            } else {
                index
            }
        }));
    }
    (sources, coords, faces)
}

/// A point of the authored head on this body's own head, in millimetres.
pub(super) fn seat(body: &Body, p: Point) -> Point {
    let region = if p[2] < 1567. {
        Region::Body
    } else {
        Region::Head
    };
    mul(body.shape.map(region, mul(p, 0.001)), 1000.)
}

/// The part on this body's own head, in millimetres.
pub(super) fn fitted(body: &Body, part: &Part) -> Vec<Point> {
    let face = Surface::for_name(&part.sections[0].name) == Surface::Face;
    let scale = body.shape.eye_scale();
    part.rest_mm
        .iter()
        .map(|&p| {
            let mut at = seat(body, p);
            if face {
                at[1] -= crate::expression::lid_bank(p, scale);
            }
            at
        })
        .collect()
}

/// What decides how a part looks on one person in one clip.
pub(super) struct Look<'a> {
    pub skin: &'a Skin,
    pub lift: Option<&'a super::lake::Lift>,
    pub face_bends: &'a [Bend],
    pub growth: &'a Growth,
    pub weld: Option<&'a Weld>,
    pub acting: Option<&'a Acting<'a>>,
    pub sheet: &'a Sheet,
}

pub(super) struct Drawn {
    pub sections: Vec<(String, Value, Shapes)>,
    pub bends: Vec<Bend>,
}

// Use the same landmark as the mouth-width fit. Pick the material point
// before fitting, skinning, and making copies at atlas and animation seams.
fn mouth_corners(rest_mm: &[Point]) -> [usize; 2] {
    let [x, y, z] = MOUTH_CORNER_MM;
    [x, -x].map(|side| {
        let distance = |i: usize| {
            let d = sub(rest_mm[i], [side, y, z]);
            dot(d, d)
        };
        (0..rest_mm.len())
            .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
            .expect("the face has vertices")
    })
}

/// One draw for each section of a part, and two more for the skin of it that facial actions move.
/// On a welded figure the skin takes its place and its normals from the joined surface, and stops at
/// the cut.
pub(super) fn primitives(body: &Body, part: &Part, look: &Look, data: &mut Buffer) -> Drawn {
    let Look {
        skin,
        growth,
        sheet,
        ..
    } = look;
    let primary = &part.sections[0];
    let kind = Surface::for_name(&primary.name);
    let weld = look.weld.filter(|_| kind == Surface::Face);
    let (mapped, ns) = match weld {
        Some(w) => (Cow::Borrowed(&w.points), Cow::Borrowed(&w.normals)),
        None => {
            let mapped = fitted(body, part);
            let ns = normals(&mapped, &part.faces);
            (Cow::Owned(mapped), Cow::Owned(ns))
        }
    };
    let (mut sources, mut coords, mut faces) = chart(part, kind);
    // A point where two pieces of the sheet meet appears once for each.
    let mut places = Vec::new();
    if kind == Surface::Face {
        let mut slots = std::collections::BTreeMap::new();
        let mut from = Vec::new();
        for (t, f) in faces.iter_mut().enumerate() {
            let (piece, _) = sheet.piece(t);
            *f = f.map(|i| {
                *slots.entry((i, piece)).or_insert_with(|| {
                    from.push(i as usize);
                    places.push(sheet.uv(piece, part.rest_mm[sources[i as usize]]));
                    from.len() as u32 - 1
                })
            });
        }
        sources = from.iter().map(|&i| sources[i]).collect();
        coords = from.iter().map(|&i| coords[i]).collect();
    }
    let skull = primary.vertices;
    let corners = (kind == Surface::Face).then(|| mouth_corners(&part.rest_mm[..skull]));
    let colour = |i: usize| {
        let p = part.rest_mm[i];
        let colour = skin.at(kind, p, part.landmarks[i]);
        // The ears follow the skull in this mesh and grow no hair.
        if kind == Surface::Face && i < skull {
            growth.tint(colour, p)
        } else {
            colour
        }
    };
    let tangents = match kind {
        Surface::Face => {
            let pick = |v: &[Point]| -> Vec<Point> { sources.iter().map(|&i| v[i]).collect() };
            tangents(&pick(&mapped), &pick(&ns), &places, &faces)
        }
        _ => Vec::new(),
    };
    // Keep the face and both ears independently addressable in glTF. Each carries only the
    // points it draws, with the same normal, tangent, colour and rig attributes at each join.
    let mut starts = Vec::with_capacity(3 * part.sections.len());
    let mut offset = 0;
    for s in &part.sections {
        starts.extend(["", "_moving_left", "_moving_right"].map(|piece| (s, offset, piece)));
        offset += s.triangles;
    }
    let bends = match look.acting {
        Some(a) if kind == Surface::Face => a.bends(part, &mapped),
        Some(_) if kind == Surface::Tear => Bend::on_rim(part, &mapped, look.face_bends),
        _ => Vec::new(),
    };
    let moves: Vec<_> = (0..part.rest_mm.len())
        .map(|i| bends.iter().any(|b| b.moves(i)))
        .collect();
    // A viewer keeps every shape for every point of a mesh, up to a limit. So the skin that moves is
    // drawn apart from the rest, and in two halves, as most actions reach one side only. A tear
    // line stays in one piece.
    let piece = |f: &[u32; 3]| {
        if kind != Surface::Face || !f.iter().any(|&i| moves[i as usize]) {
            return "";
        }
        let x: f64 = f.iter().map(|&i| part.rest_mm[i as usize][0]).sum();
        if x >= 0. {
            "_moving_left"
        } else {
            "_moving_right"
        }
    };
    let mut draws = Vec::with_capacity(starts.len());
    for (s, offset, own) in starts {
        let end = offset + s.triangles;
        let mut slots = vec![u32::MAX; sources.len()];
        let mut used = Vec::new();
        let mut indices = Vec::with_capacity(s.triangles * 3);
        for (_, face) in part.faces[offset..end]
            .iter()
            .zip(&faces[offset..end])
            .filter(|(rest, _)| piece(rest) == own)
            .filter(|(rest, _)| weld.is_none() || drawn(part, rest.as_slice()))
        {
            for &i in face {
                let slot = &mut slots[i as usize];
                if *slot == u32::MAX {
                    *slot = used.len() as u32;
                    used.push(i as usize);
                }
                indices.push(*slot);
            }
        }
        if used.is_empty() {
            continue;
        }
        let from = || used.iter().map(|&k| sources[k]);
        let joints: Vec<_> = from()
            .flat_map(|i| part.joints[i * 4..i * 4 + 4].iter().copied())
            .collect();
        // The portrait pack already stores weights in exact shares of 65535.
        let mut attr = json!({
            "POSITION":data.floats(from().map(|i|y_up(mul(mapped[i],0.001))),"VEC3",true,true),
            "NORMAL":data.floats(from().map(|i|y_up(ns[i])),"VEC3",true,false),
            "JOINTS_0":data.write(&joints,"VEC4",5121,used.len(),Some(34962)),
            "WEIGHTS_0":data.shares(from().map(|i|part.weights[i])),
        });
        attr["COLOR_0"] = json!(data.floats(from().map(colour), "VEC3", true, false));
        if kind == Surface::Face {
            let turned = used.iter().map(|&k| tangents[k]);
            attr["TANGENT"] = json!(data.floats(turned, "VEC4", true, false));
            let places = used.iter().map(|&k| places[k]);
            attr["TEXCOORD_1"] = json!(data.floats(places, "VEC2", true, false));
        }
        if matches!(kind, Surface::Face | Surface::Globe) {
            let coords = used.iter().map(|&k| coords[k]);
            attr["TEXCOORD_0"] = json!(data.floats(coords, "VEC2", true, false));
        }
        let (component, bytes) = element_bytes(&indices, used.len());
        let idx = data.write(&bytes, "SCALAR", component, indices.len(), Some(34963));
        let mut primitive = json!({
            "attributes": attr, "indices": idx, "material": kind.material(),
            "extras": {"part": s.name}
        });
        let order = from().collect::<Vec<_>>();
        if let Some(pair) = corners {
            for (side, source) in ["left", "right"].into_iter().zip(pair) {
                if let Some(vertex) = order.iter().position(|&i| i == source) {
                    primitive["extras"]["mouthCorners"][side] = json!({
                        "vertex": vertex, "source": source, "restMm": part.rest_mm[source]
                    });
                }
            }
        }
        let shapes = match look.lift {
            Some(lift) => Shapes::fold(lift, body, part, &mapped, &order, data),
            None => Shapes::of(&bends, &order, data),
        };
        draws.push((format!("{}{own}", s.name), primitive, shapes));
    }
    Drawn {
        sections: draws,
        bends,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouth_width_follows_two_distinct_points_on_the_original_skin() {
        let face = super::super::pack::parts()
            .unwrap()
            .iter()
            .find(|part| part.sections[0].name == "face")
            .unwrap();
        let points = &face.rest_mm[..face.sections[0].vertices];
        let pair = mouth_corners(points);
        let [x, y, z] = MOUTH_CORNER_MM;
        for (i, side) in pair.into_iter().zip([x, -x]) {
            assert!(length(sub(points[i], [side, y, z])) < 1.5);
        }
        let [left, right] = pair.map(|i| points[i]);
        assert_eq!(mouth_corners(&[right, [0., y, z], left]), [2, 0]);
    }

    /// A viewer builds the third axis from the normal, the tangent and its sign. It has to point
    /// up the image, or relief is lit as if it were turned inside out along that axis.
    #[test]
    fn relief_is_lit_from_the_side_that_the_light_is_on() {
        let wall = [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]];
        let out = [[0., -1., 0.]; 4];
        for mirror in [1., -1.] {
            let coords = wall.map(|[x, _, z]| [mirror * x, -z]);
            for [x, y, z, sign] in tangents(&wall, &out, &coords, &[[0, 1, 2], [0, 2, 3]]) {
                let up = mul(cross(y_up(out[0]), [x, y, z]), sign);
                let along = [mirror, 0., 0.];
                assert!(dot([x, y, z], along) > 0.999 && up[1] > 0.999, "{up:?}");
            }
        }
    }
}
