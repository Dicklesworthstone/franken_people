//! One figure in one file: the posable body, with the detailed head welded to it at the base
//! of the neck. Both were authored in the same rest frame and follow the same rig.
use super::{
    mesh::{fitted, tangents},
    micro::{TILE_MM, noise},
    pack::{Landmark, Part},
    pigment::{Skin, Surface},
};
use crate::{
    Body, Point,
    gltf::{Buffer, y_up},
    math::{add, cross, mix, mul, normals, sub},
    shape::smooth,
};
use serde_json::{Value, json};

/// Both surfaces carry a level ring at this rest height. The head is drawn from it upward.
pub(super) const CUT_MM: f64 = 1542.;
/// The body is drawn up to its next ring down. A band of triangles closes the step.
const BODY_MM: f64 = 1538.;
/// The two necks differ by about a millimetre. The head takes up the difference by here.
const FREE_MM: f64 = 1588.;
/// Middle of the neck along Y.
const AXIS_MM: f64 = 14.5;
const LEVEL_MM: f64 = 0.01;

/// Index of the matte study material, after those of the head.
pub(super) const NEUTRAL: usize = 6;

/// Bodies under 18 keep the matte study surface below the neck.
pub(super) fn neutral(body: &Body) -> bool {
    body.person().request.age_years < 18.
}

/// Bearing around the neck. Zero is straight ahead, and the left side is positive.
fn bearing([x, y, _]: Point) -> f64 {
    x.atan2(AXIS_MM - y)
}

/// Points on the level ring at one rest height, in order of bearing.
fn ring(rest_mm: impl Iterator<Item = Point>, height: f64) -> Vec<(f64, usize)> {
    let mut out: Vec<_> = rest_mm
        .enumerate()
        .filter(|(_, p)| (p[2] - height).abs() < LEVEL_MM)
        .map(|(i, p)| (bearing(p), i))
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Value at a bearing on a closed curve that is sampled in order of bearing.
fn along(curve: &[(f64, Point)], at: f64) -> Point {
    const TURN: f64 = std::f64::consts::TAU;
    let n = curve.len();
    let k = curve.partition_point(|c| c.0 <= at);
    let (a, b) = (curve[(k + n - 1) % n], curve[k % n]);
    let from = if k == 0 { a.0 - TURN } else { a.0 };
    let to = if k == n { b.0 + TURN } else { b.0 };
    mix(a.1, b.1, (at - from) / (to - from))
}

/// The pore field of the head laid flat on one side of the body. `side` is the axis it faces along.
fn patch(side: usize, p: Point) -> [f64; 2] {
    let [a, b] = [[p[1], p[2]], [p[0], p[2]], [p[0], p[1]]][side];
    let du = 0.19 * b + 2.8 * noise((a + 0.6 * p[side]) / 19., b / 21., 2048);
    let dv = 0.14 * a + 2.3 * noise((a - 0.4 * p[side]) / 17., b / 16., 2048);
    [(a + du) / TILE_MM, (dv - b) / TILE_MM]
}

/// Triangles between two rings, facing outward.
fn band(lower: &[(f64, usize)], upper: &[(f64, usize)]) -> Vec<[u32; 3]> {
    const TURN: f64 = std::f64::consts::TAU;
    let at = |r: &[(f64, usize)], i: usize| r[i % r.len()].0 + TURN * (i / r.len()) as f64;
    let id = |r: &[(f64, usize)], i: usize| r[i % r.len()].1 as u32;
    let (n, m) = (lower.len(), upper.len());
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::with_capacity(n + m);
    while i < n || j < m {
        if j == m || (i < n && at(lower, i + 1) <= at(upper, j + 1)) {
            out.push([id(lower, i), id(lower, i + 1), id(upper, j)]);
            i += 1;
        } else {
            out.push([id(lower, i), id(upper, j + 1), id(upper, j)]);
            j += 1;
        }
    }
    out
}

/// The joined surface. Head points follow the body points in one numbering.
pub(super) struct Weld {
    /// Fitted head points in millimetres, moved onto the body's neck near the cut.
    pub points: Vec<Point>,
    /// Normals of the joined surface at the head points.
    pub normals: Vec<Point>,
    body_normals: Vec<Point>,
    /// The body below the cut and the band that joins it to the head.
    faces: Vec<[u32; 3]>,
}

impl Weld {
    pub(super) fn new(body: &Body, face: &Part) -> Self {
        let rest = || body.basis.points.iter().map(|&p| mul(p, 1000.));
        let own = ring(face.rest_mm.iter().copied(), CUT_MM);
        let target: Vec<_> = ring(rest(), CUT_MM)
            .into_iter()
            .map(|(a, i)| (a, mul(body.vertices[i], 1000.)))
            .collect();
        let mut points = fitted(body, face);
        let gap: Vec<_> = own
            .iter()
            .map(|&(a, i)| (a, sub(along(&target, a), points[i])))
            .collect();
        for (p, &r) in points.iter_mut().zip(&face.rest_mm) {
            let near = smooth(r[2], FREE_MM, CUT_MM);
            if near > 0. {
                *p = add(*p, mul(along(&gap, bearing(r)), near));
            }
        }
        let base = body.vertices.len();
        let shifted: Vec<_> = own.iter().map(|&(a, i)| (a, i + base)).collect();
        let mut faces: Vec<[u32; 3]> = body
            .triangles()
            .iter()
            .filter(|t| {
                t.iter()
                    .all(|&i| body.basis.points[i as usize][2] * 1000. < BODY_MM + LEVEL_MM)
            })
            .copied()
            .collect();
        faces.extend(band(&ring(rest(), BODY_MM), &shifted));
        let all: Vec<_> = body
            .vertices
            .iter()
            .map(|&p| mul(p, 1000.))
            .chain(points.iter().copied())
            .collect();
        let mut closed = faces.clone();
        closed.extend(
            face.faces
                .iter()
                .filter(|t| drawn(face, t.as_slice()))
                .map(|t| t.map(|i| i + base as u32)),
        );
        let mut body_normals = normals(&all, &closed);
        let normals = body_normals.split_off(base);
        Self {
            points,
            normals,
            body_normals,
            faces,
        }
    }

    /// The body's own skin, and which body point each output point came from. Points shared
    /// with the head have none.
    pub(super) fn body(
        &self,
        body: &Body,
        face: &Part,
        skin: &Skin,
        data: &mut Buffer,
    ) -> (Value, Vec<Option<usize>>) {
        let base = body.vertices.len();
        let rest = |i: usize| match i.checked_sub(base) {
            None => mul(body.basis.points[i], 1000.),
            Some(k) => face.rest_mm[k],
        };
        // Lay the pore field on each side of the body. A point where two sides meet appears
        // once for each.
        let mut slots = vec![[u32::MAX; 3]; base + self.points.len()];
        let mut sources = Vec::new();
        let mut coords = Vec::new();
        let mut faces = Vec::with_capacity(self.faces.len());
        for t in &self.faces {
            let [a, b, c] = t.map(|i| rest(i as usize));
            let n = cross(sub(b, a), sub(c, a)).map(f64::abs);
            let side = (0..3).fold(0, |k, i| if n[i] > n[k] { i } else { k });
            faces.push(t.map(|i| {
                let i = i as usize;
                if slots[i][side] == u32::MAX {
                    slots[i][side] = sources.len() as u32;
                    sources.push(i);
                    coords.push(patch(side, rest(i)));
                }
                slots[i][side]
            }));
        }
        let point = |i: usize| match i.checked_sub(base) {
            None => mul(body.vertices[i], 1000.),
            Some(k) => self.points[k],
        };
        let points: Vec<_> = sources.iter().map(|&i| point(i)).collect();
        let ns: Vec<_> = sources
            .iter()
            .map(|&i| match i.checked_sub(base) {
                None => self.body_normals[i],
                Some(k) => self.normals[k],
            })
            .collect();
        let mut joints = Vec::with_capacity(4 * sources.len());
        let mut weights = Vec::with_capacity(sources.len());
        for &i in &sources {
            if let Some(k) = i.checked_sub(base) {
                joints.extend_from_slice(&face.joints[4 * k..4 * k + 4]);
                weights.push(face.weights[k]);
            } else {
                let row = &body.skin()[i];
                let sum: f64 = row.weights[..4].iter().sum();
                let four = [0, 1, 2, 3].map(|k| row.weights[k] / sum);
                joints.extend([0, 1, 2, 3].map(|k| if four[k] > 0. { row.joints[k] } else { 0 }));
                weights.push(four);
            }
        }
        // Far from the lips, on a surface that has none.
        let plain = Landmark {
            height_mm: -20.,
            recess: 0.,
        };
        let colours = sources.iter().map(|&i| {
            let mark = i.checked_sub(base).map_or(plain, |k| face.landmarks[k]);
            skin.at(Surface::Face, rest(i), mark)
        });
        let count = sources.len();
        let indices: Vec<u8> = faces
            .iter()
            .flatten()
            .flat_map(|i| i.to_le_bytes())
            .collect();
        let mut primitive = json!({
            "attributes":{
                "POSITION":data.floats(points.iter().map(|&p|y_up(mul(p,0.001))),"VEC3",true,true),
                "NORMAL":data.floats(ns.iter().map(|&n|y_up(n)),"VEC3",true,false),
                "TANGENT":data.floats(tangents(&points,&ns,&coords,&faces),"VEC4",true,false),
                "TEXCOORD_0":data.floats(coords.iter().copied(),"VEC2",true,false),
                "JOINTS_0":data.write(&joints,"VEC4",5121,count,Some(34962)),
                "WEIGHTS_0":data.floats(weights,"VEC4",true,false),
            },
            "indices":data.write(&indices,"SCALAR",5125,indices.len()/4,Some(34963)),
            "material":Surface::Face.material(),
            "extras":{"part":"body"}
        });
        if neutral(body) {
            primitive["material"] = json!(NEUTRAL);
        } else {
            primitive["attributes"]["COLOR_0"] = json!(data.floats(colours, "VEC3", true, false));
        }
        let order = sources.iter().map(|&i| (i < base).then_some(i)).collect();
        (primitive, order)
    }
}

/// Whether a triangle of the head study belongs to a welded figure.
pub(super) fn drawn(face: &Part, triangle: &[u32]) -> bool {
    triangle
        .iter()
        .all(|&i| face.rest_mm[i as usize][2] > CUT_MM - LEVEL_MM)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, Pose, Sample, parse, portrait::pack};
    use std::collections::BTreeMap;

    fn face() -> &'static Part {
        &pack::parts().unwrap()[2]
    }

    #[test]
    fn head_and_body_form_one_closed_skin() {
        for text in [EXAMPLE_ADULT, EXAMPLE_CHILD, "26y woman 165cm 60kg"] {
            let body = Body::fit(&parse(text).unwrap()).unwrap();
            let face = face();
            let mut most = 0_f64;
            let weld = Weld::new(&body, face);
            let base = body.vertices.len() as u32;
            let head = face.faces.iter().filter(|t| drawn(face, t.as_slice()));
            let all: Vec<_> = weld
                .faces
                .iter()
                .copied()
                .chain(head.map(|t| t.map(|i| i + base)))
                .collect();
            // Every edge is used once in each direction, so there is no gap and no flap.
            let mut edges = BTreeMap::new();
            for t in &all {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *edges.entry((a, b)).or_insert(0) += 1;
                }
            }
            assert!(
                edges
                    .iter()
                    .all(|(&(a, b), &n)| n == 1 && edges.contains_key(&(b, a)))
            );
            // The weld moves the neck by little, and the head above it not at all.
            let free = fitted(&body, face);
            for ((p, q), r) in weld.points.iter().zip(&free).zip(&face.rest_mm) {
                let moved = crate::math::dist(*p, *q);
                if r[2] >= FREE_MM {
                    assert_eq!(p, q);
                } else if r[2] >= CUT_MM {
                    assert!(moved < 4., "{text} {moved}");
                }
            }
            // The body's own collar folds by up to 14 degrees here. The join adds little to it.
            let own = crate::math::normals(&body.vertices, body.triangles());
            let upper = ring(body.basis.points.iter().map(|&p| mul(p, 1000.)), CUT_MM);
            for (at, i) in ring(face.rest_mm.iter().copied(), CUT_MM) {
                let n = weld.normals[i];
                let near = body
                    .vertices
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| (body.basis.points[*k][2] * 1000. - BODY_MM).abs() < LEVEL_MM)
                    .min_by(|a, b| {
                        let d = |v: &Point| crate::math::dist(mul(*v, 1000.), weld.points[i]);
                        d(a.1).total_cmp(&d(b.1))
                    })
                    .unwrap()
                    .0;
                let above = upper
                    .iter()
                    .min_by(|a, b| (a.0 - at).abs().total_cmp(&(b.0 - at).abs()))
                    .unwrap()
                    .1;
                let turn = |a, b| crate::math::dot(a, b).clamp(-1., 1.).acos().to_degrees();
                let joined = turn(n, weld.body_normals[near]);
                let before = turn(own[above], own[near]);
                most = most.max(joined - before);
            }
            assert!(most < 8., "{text} {most}");
        }
    }

    fn document(glb: &[u8]) -> Value {
        let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        serde_json::from_slice(&glb[20..20 + length]).unwrap()
    }

    #[test]
    fn a_young_body_keeps_the_matte_study_surface() {
        for (text, name) in [
            (EXAMPLE_CHILD, "Neutral anatomical inspection"),
            (EXAMPLE_ADULT, "Epidermis"),
        ] {
            let body = Body::fit(&parse(text).unwrap()).unwrap();
            let frame = body.pose(&Pose::preset("stand").unwrap()).unwrap();
            let glb = body.person_glb(&[Sample { time_s: 0., frame }]).unwrap();
            let doc = document(&glb);
            let primitive = &doc["meshes"][0]["primitives"][0];
            let material = &doc["materials"][primitive["material"].as_u64().unwrap() as usize];
            assert_eq!(material["name"], name);
            let painted = primitive["attributes"].get("COLOR_0").is_some();
            assert_eq!(painted, name == "Epidermis");
        }
    }

    #[test]
    fn a_bent_figure_carries_its_correctives_in_the_new_order() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let mut pose = Pose::preset("stand").unwrap();
        pose.edit("knee=70").unwrap();
        let frame = body.pose(&pose).unwrap();
        let glb = body.person_glb(&[Sample { time_s: 0., frame }]).unwrap();
        let doc = document(&glb);
        let primitive = &doc["meshes"][0]["primitives"][0];
        let count = |i: &Value| doc["accessors"][i.as_u64().unwrap() as usize]["count"].clone();
        let points = count(&primitive["attributes"]["POSITION"]);
        for target in primitive["targets"].as_array().unwrap() {
            assert_eq!(count(&target["POSITION"]), points);
            assert_eq!(count(&target["NORMAL"]), points);
        }
        assert_eq!(doc["nodes"][crate::JOINTS]["mesh"], 0);
        let names: Vec<_> = doc["meshes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["name"].as_str().unwrap())
            .collect();
        for part in ["body", "face", "globe_L", "hair"] {
            assert!(names.contains(&part), "{part}");
        }
    }
}
