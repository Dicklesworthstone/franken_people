//! One figure in one file: the posable body, with the detailed head welded to it at the base
//! of the neck. Both were authored in the same rest frame and follow the same rig.
use super::{
    atlas::Sheet,
    detail::Detail,
    limbs::{Limbs, digit},
    mesh::{fitted, tangents},
    micro::{TILE_MM, noise},
    pack::{Landmark, Part},
    pigment::{Skin, Surface},
};
use crate::{
    Body, Point, Result,
    basis::Region,
    gltf::{Buffer, y_up},
    math::{add, cross, mix, mul, normals, sub, unit},
    shape::smooth,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Both surfaces carry a level ring at this rest height. The head is drawn from it upward.
pub(super) const CUT_MM: f64 = 1542.;
/// The body is drawn up to its next ring down. A band of triangles closes the step.
const BODY_MM: f64 = 1538.;
/// Last common level section before the two napes follow different paths.
const TANGENT_MM: f64 = 1546.;
/// The head takes up the remaining difference by here.
const FREE_MM: f64 = 1588.;
/// Middle of the neck along Y.
const AXIS_MM: f64 = 14.5;
const LEVEL_MM: f64 = 0.01;

/// Index of one more material after those of the head: the nails of an adult, or the matte study
/// surface of a younger body.
pub(super) const LAST: usize = 6;
/// The skin below the neck of an adult comes after it. Its two images follow those of the head.
pub(super) const SKIN: usize = 7;
pub(super) const SHEET: usize = 4;

pub(super) fn last_material(body: &Body) -> Value {
    if neutral(body) {
        return crate::gltf::study_material();
    }
    json!({"name":"Nail plate","pbrMetallicRoughness":{"metallicFactor":0.,"roughnessFactor":0.36},
        "extensions":{"KHR_materials_ior":{"ior":1.51}}})
}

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

/// The skin of the body, ready to be drawn.
pub(super) struct Drawn {
    pub primitive: Value,
    /// Which body point each output point came from. Points shared with the head have none.
    pub order: Vec<Option<usize>>,
    /// Colour and relief of the skin sheet, for an adult.
    pub images: Option<[Vec<u8>; 2]>,
}

/// A point where the outline of a nail crosses an edge, as a share of the edge's length.
type Crossing = ([u32; 2], f64);

/// Part the triangles along the line where a value changes sign: the negative side first, then
/// the positive. Both use the same new points on the line, which are numbered from `first`.
fn part_along(
    faces: &[[u32; 3]],
    value: impl Fn(u32) -> f64,
    first: u32,
) -> ([Vec<[u32; 3]>; 2], Vec<Crossing>) {
    let mut sides = [Vec::with_capacity(faces.len()), Vec::new()];
    let mut crossings: Vec<Crossing> = Vec::new();
    let mut known = BTreeMap::new();
    for t in faces {
        let inside = t.map(|i| value(i) > 0.);
        let differs = |k: usize, n: usize| inside[k] != inside[(k + n) % 3];
        // The corner that is alone on its side of the line.
        let Some(k) = (0..3).find(|&k| differs(k, 1) && differs(k, 2)) else {
            sides[usize::from(inside[0])].push(*t);
            continue;
        };
        let mut meet = |p: u32, q: u32| {
            let ends = [p.min(q), p.max(q)];
            *known.entry(ends).or_insert_with(|| {
                let [s, e] = ends.map(&value);
                // A crossing is part of the public map. Compute it once
                // at GLB precision before splitting either draw. Keeping
                // additional bits of the plate field here makes an identical
                // outline fail exact replay between native and Wasm math.
                let fraction = f64::from((s / (s - e)) as f32).clamp(0.04, 0.96);
                crossings.push((ends, fraction));
                first + crossings.len() as u32 - 1
            })
        };
        let [a, b, c] = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
        let (p, q) = (meet(a, b), meet(a, c));
        let alone = usize::from(inside[k]);
        sides[alone].push([a, p, q]);
        sides[1 - alone].extend([[p, b, c], [p, c, q]]);
    }
    (sides, crossings)
}

/// The joined surface. Head points follow the body points in one numbering, and the points on
/// the outlines of the nails follow both.
pub(super) struct Weld {
    /// Fitted head points in millimetres, moved onto the body's neck near the cut.
    pub points: Vec<Point>,
    /// Normals of the joined surface at the head points.
    pub normals: Vec<Point>,
    body_normals: Vec<Point>,
    /// The body below the cut and the band that joins it to the head, without the nails.
    faces: Vec<[u32; 3]>,
    nails: Vec<[u32; 3]>,
    outlines: Vec<Crossing>,
}

impl Weld {
    pub(super) fn new(body: &Body, face: &Part) -> Self {
        let rest = || body.basis.points.iter().map(|&p| mul(p, 1000.));
        let own = ring(face.rest_mm.iter().copied(), CUT_MM);
        let mut points = fitted(body, face);
        // Match the slope as well as the position. Carrying the cut's
        // offset straight up puts a crease where the two oblique ridges
        // travel in slightly different directions on the two necks.
        let gaps = |height, section: &[(f64, usize)]| {
            let target: Vec<_> = ring(rest(), height)
                .into_iter()
                .map(|(a, i)| (a, mul(body.vertices[i], 1000.)))
                .collect();
            section
                .iter()
                .map(|&(a, i)| (a, sub(along(&target, a), points[i])))
                .collect::<Vec<_>>()
        };
        let cut = gaps(CUT_MM, &own);
        let next = gaps(TANGENT_MM, &ring(face.rest_mm.iter().copied(), TANGENT_MM));
        for (p, &r) in points.iter_mut().zip(&face.rest_mm) {
            let near = smooth(r[2], FREE_MM, TANGENT_MM);
            if near > 0. {
                let line = if r[2] < CUT_MM + LEVEL_MM {
                    &cut
                } else {
                    &next
                };
                *p = add(*p, mul(along(line, bearing(r)), near));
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
        let mut nails = Vec::new();
        let mut outlines = Vec::new();
        if !neutral(body) {
            let plate = |i: u32| {
                let p = body.basis.points.get(i as usize);
                p.and_then(|&p| digit(mul(p, 1000.)))
                    .map_or(-1., |place| place.plate())
            };
            ([faces, nails], outlines) = part_along(&faces, plate, all.len() as u32);
        }
        Self {
            points,
            normals,
            body_normals,
            faces,
            nails,
            outlines,
        }
    }

    /// Cut an adult's skin into pieces along the limbs, each as large as this person has it. Hands
    /// and feet get finer texels.
    fn sheet(&self, body: &Body, rest: &[Point], edge: usize) -> (Sheet, Vec<Point>) {
        let part = |i: u32| {
            let p = rest[i as usize];
            let limb = match body.basis.regions.get(i as usize) {
                Some(Region::Arm) if p[2] < 925. => 7,
                Some(Region::Arm) => 5,
                Some(Region::Foot) => 3,
                Some(Region::Leg) => 1,
                _ => return 0,
            };
            limb + u8::from(p[0] < 0.)
        };
        let fine = |part: u8| match part {
            7.. => 2.4,
            3 | 4 => 1.5,
            _ => 1.,
        };
        let own: Vec<_> = (0..rest.len()).map(|i| self.place(body, i)).collect();
        (Sheet::new(&own, &self.faces, part, fine, edge), own)
    }

    /// The body's own skin, with a sheet of `edge` texels.
    pub(super) fn body(
        &self,
        body: &Body,
        face: &Part,
        skin: &Skin,
        edge: usize,
        data: &mut Buffer,
    ) -> Result<Drawn> {
        let base = body.vertices.len();
        let rest: Vec<_> = (0..base + self.points.len() + self.outlines.len())
            .map(|i| self.rest(body, face, i))
            .collect();
        let sheet = (!neutral(body)).then(|| self.sheet(body, &rest, edge));
        // Lay the pore field on each side of the body. A point where two sides or two pieces of
        // the sheet meet appears once for each.
        let mut slots: Vec<Vec<(u32, u32)>> = vec![Vec::new(); rest.len()];
        let mut sources = Vec::new();
        let mut coords = Vec::new();
        let mut places = Vec::new();
        let mut faces = Vec::with_capacity(self.faces.len());
        for (k, t) in self.faces.iter().enumerate() {
            let (piece, side) = if let Some((s, _)) = &sheet {
                s.piece(k)
            } else {
                let [a, b, c] = t.map(|i| rest[i as usize]);
                let n = cross(sub(b, a), sub(c, a)).map(f64::abs);
                let side = (0..3).fold(0, |k, i| if n[i] > n[k] { i } else { k });
                (side as u32, side)
            };
            faces.push(t.map(|i| {
                let i = i as usize;
                if let Some(s) = slots[i].iter().find(|s| s.0 == piece) {
                    return s.1;
                }
                let slot = sources.len() as u32;
                slots[i].push((piece, slot));
                sources.push(i);
                coords.push(patch(side, rest[i]));
                places.extend(sheet.as_ref().map(|(s, own)| s.uv(piece, own[i])));
                slot
            }));
        }
        let points: Vec<_> = sources.iter().map(|&i| self.place(body, i)).collect();
        let ns: Vec<_> = sources.iter().map(|&i| self.normal(i)).collect();
        // Far from the lips, on a surface that has none.
        let plain = Landmark {
            height_mm: -20.,
            recess: 0.,
        };
        let limbs = Limbs::new(body);
        let colours = sources.iter().zip(&ns).map(|(&i, &n)| {
            let mark = i.checked_sub(base).and_then(|k| face.landmarks.get(k));
            let even = skin.at(Surface::Face, rest[i], *mark.unwrap_or(&plain));
            limbs.skin(even, rest[i], n)
        });
        let mut attributes = self.attributes(body, face, &sources, data);
        // Tangents belong to the coordinates of the relief.
        let relief = if sheet.is_some() { &places } else { &coords };
        let turned = tangents(&points, &ns, relief, &faces);
        attributes["TANGENT"] = json!(data.floats(turned, "VEC4", true, false));
        attributes["TEXCOORD_0"] = json!(data.floats(coords.iter().copied(), "VEC2", true, false));
        let mut material = LAST;
        let mut images = None;
        if let Some((sheet, own)) = &sheet {
            attributes["COLOR_0"] = json!(data.floats(colours, "VEC3", true, false));
            attributes["TEXCOORD_1"] = json!(data.floats(places, "VEC2", true, false));
            material = SKIN;
            let detail = Detail::new(body);
            let out = normals(&rest, &self.faces);
            images = Some(sheet.paint(own, &rest, &out, own, &self.faces, |p, n, at| {
                detail.on(p, n, at)
            })?);
        }
        let indices: Vec<u8> = faces
            .iter()
            .flatten()
            .flat_map(|i| i.to_le_bytes())
            .collect();
        let primitive = json!({
            "attributes":attributes,
            "indices":data.write(&indices,"SCALAR",5125,indices.len()/4,Some(34963)),
            "material":material,
            "extras":{"part":"body"}
        });
        Ok(Drawn {
            primitive,
            order: sources.iter().map(|&i| (i < base).then_some(i)).collect(),
            images,
        })
    }

    /// The twenty nail plates. A young body has none, because its surface is left plain.
    pub(super) fn nails(&self, body: &Body, face: &Part, data: &mut Buffer) -> Option<Value> {
        if self.nails.is_empty() {
            return None;
        }
        let mut slots = BTreeMap::new();
        let mut from = Vec::new();
        let mut indices = Vec::with_capacity(12 * self.nails.len());
        for &i in self.nails.iter().flatten() {
            let slot = *slots.entry(i).or_insert_with(|| {
                from.push(i as usize);
                from.len() as u32 - 1
            });
            indices.extend(slot.to_le_bytes());
        }
        let limbs = Limbs::new(body);
        let mut attributes = self.attributes(body, face, &from, data);
        let colours = from.iter().map(|&i| limbs.nail(self.rest(body, face, i)));
        attributes["COLOR_0"] = json!(data.floats(colours, "VEC3", true, false));
        Some(json!({
            "attributes":attributes,
            "indices":data.write(&indices,"SCALAR",5125,indices.len()/4,Some(34963)),
            "material":LAST,
            "extras":{"part":"nails"}
        }))
    }

    /// A value at any point of the joined surface, from its values on the body and the head.
    fn value(
        &self,
        i: usize,
        body: &dyn Fn(usize) -> Point,
        head: &dyn Fn(usize) -> Point,
    ) -> Point {
        let base = self.body_normals.len();
        let outlines = base + self.points.len();
        if i < base {
            body(i)
        } else if i < outlines {
            head(i - base)
        } else {
            let (ends, at) = self.outlines[i - outlines];
            let [a, b] = ends.map(|k| self.value(k as usize, body, head));
            mix(a, b, at)
        }
    }

    fn rest(&self, body: &Body, face: &Part, i: usize) -> Point {
        self.value(i, &|k| mul(body.basis.points[k], 1000.), &|k| {
            face.rest_mm[k]
        })
    }

    fn place(&self, body: &Body, i: usize) -> Point {
        self.value(i, &|k| mul(body.vertices[k], 1000.), &|k| self.points[k])
    }

    fn normal(&self, i: usize) -> Point {
        unit(self.value(i, &|k| self.body_normals[k], &|k| self.normals[k]))
    }

    /// Portable shares, using the same projection as the fitted envelope.
    fn rig(&self, body: &Body, face: &Part, i: usize) -> ([u8; 4], [f64; 4]) {
        const FOUR: [usize; 4] = [0, 1, 2, 3];
        let base = self.body_normals.len();
        if i < base {
            return body.skin()[i].compact();
        }
        let k = i - base;
        if k < self.points.len() {
            return (FOUR.map(|n| face.joints[4 * k + n]), face.weights[k]);
        }
        let (ends, at) = self.outlines[k - self.points.len()];
        let mut shares = BTreeMap::new();
        for (end, share) in ends.into_iter().zip([1. - at, at]) {
            let (joints, weights) = self.rig(body, face, end as usize);
            for (j, w) in joints.into_iter().zip(weights) {
                *shares.entry(j).or_insert(0.) += share * w;
            }
        }
        let mut shares: Vec<(u8, f64)> = shares.into_iter().filter(|s| s.1 > 0.).collect();
        shares.sort_by(|a, b| b.1.total_cmp(&a.1));
        shares.resize(4, (0, 0.));
        let sum: f64 = shares.iter().map(|s| s.1).sum();
        (FOUR.map(|k| shares[k].0), FOUR.map(|k| shares[k].1 / sum))
    }

    /// Keep the original edge interpolation, fitted point and exported
    /// skin weights of each cut. Only a material-site query needs this table.
    pub(super) fn addresses(self, body: &Body, face: &Part) -> super::JoinedSkin {
        let first_cut = body.vertices.len() + self.points.len();
        let cuts = self
            .outlines
            .iter()
            .enumerate()
            .map(|(k, &(ends, fraction))| {
                let i = first_cut + k;
                super::NailCut {
                    ends,
                    fraction,
                    point_m: mul(self.place(body, i), 0.001),
                    skin: self.rig(body, face, i),
                }
            })
            .collect();
        super::JoinedSkin {
            draws: [self.faces, self.nails],
            first_cut,
            cuts,
        }
    }

    /// The attributes that every draw of this surface has.
    fn attributes(&self, body: &Body, face: &Part, from: &[usize], data: &mut Buffer) -> Value {
        let (joints, weights): (Vec<_>, Vec<_>) =
            from.iter().map(|&i| self.rig(body, face, i)).unzip();
        let places = from.iter().map(|&i| y_up(mul(self.place(body, i), 0.001)));
        json!({
            "POSITION":data.floats(places,"VEC3",true,true),
            "NORMAL":data.floats(from.iter().map(|&i|y_up(self.normal(i))),"VEC3",true,false),
            "JOINTS_0":data.write(joints.as_flattened(),"VEC4",5121,from.len(),Some(34962)),
            "WEIGHTS_0":data.floats(weights,"VEC4",true,false),
        })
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

    fn face() -> &'static Part {
        &pack::parts().unwrap()[2]
    }

    #[test]
    fn nail_edges_have_one_portable_address_for_both_draws() {
        let cut = |s: f64| part_along(&[[0, 1, 2], [1, 0, 3]], |i| if i == 0 { s } else { -2. }, 4);
        // A one-ULP perturbation in a plate evaluation must not change
        // these two child charts. A resolved change in the outline must.
        let (faces, edges) = cut(1.);
        assert_eq!((faces.clone(), edges.clone()), cut(1_f64.next_up()));
        assert_ne!(edges, cut(1.001).1);
        assert_eq!(edges.len(), 3);
        let k = edges.iter().position(|x| x.0 == [0, 1]).unwrap();
        assert_eq!(edges[k].1, f64::from(1_f32 / 3.));
        for draw in faces {
            assert!(draw.iter().any(|t| t.contains(&(4 + k as u32))));
        }
    }

    #[test]
    fn head_and_body_form_one_closed_skin() {
        for text in [
            EXAMPLE_ADULT,
            EXAMPLE_CHILD,
            "26y woman 165cm 60kg",
            "55y man 175cm 120kg",
        ] {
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
                .chain(weld.nails.iter().copied())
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
            // Each of the first two portrait rings follows the original
            // body contour, including the interval crossing the back seam.
            for height in [CUT_MM, TANGENT_MM] {
                let contour: Vec<_> =
                    ring(body.basis.points.iter().map(|&p| mul(p, 1000.)), height)
                        .into_iter()
                        .map(|(at, i)| (at, mul(body.vertices[i], 1000.)))
                        .collect();
                let section = ring(face.rest_mm.iter().copied(), height);
                assert!(!contour.is_empty() && !section.is_empty());
                for (at, i) in section {
                    let error = crate::math::dist(weld.points[i], along(&contour, at));
                    assert!(error < 1e-9, "{text} at {height} mm: {error} mm");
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

    #[test]
    fn every_bit_of_skin_has_a_place_of_its_own_on_the_sheet() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let weld = Weld::new(&body, face());
        let count = weld.body_normals.len() + weld.points.len() + weld.outlines.len();
        let rest: Vec<_> = (0..count).map(|i| weld.rest(&body, face(), i)).collect();
        let (sheet, own) = weld.sheet(&body, &rest, 2048);
        let [together, once] = sheet.covered(&own, &weld.faces);
        // The skin fills half the sheet, and two pieces never share a texel.
        assert!((together / once - 1.).abs() < 0.002, "{together} {once}");
        assert!(once > 0.4 * 2048. * 2048., "{once}");
    }

    fn document(glb: &[u8]) -> Value {
        let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        serde_json::from_slice(&glb[20..20 + length]).unwrap()
    }

    /// The two globes have the same optics but a different chart.
    /// Follow the references all the way to the embedded PNG bytes.
    fn check_eyes(doc: &Value, glb: &[u8]) {
        let bytes = 28 + u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let mut charts = Vec::new();
        let mut finishes = Vec::new();
        for side in ["L", "R"] {
            let name = format!("globe_{side}");
            let mesh = doc["meshes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|m| m["name"] == name)
                .unwrap();
            let material = mesh["primitives"][0]["material"].as_u64().unwrap() as usize;
            let mut film = doc["materials"][material].clone();
            assert_eq!(film["name"], "Corneal film and sclera");
            let paint = film["pbrMetallicRoughness"]["baseColorTexture"]["index"]
                .take()
                .as_u64()
                .unwrap() as usize;
            let image = doc["textures"][paint]["source"].as_u64().unwrap() as usize;
            let view = doc["images"][image]["bufferView"].as_u64().unwrap() as usize;
            let buffer = &doc["bufferViews"][view];
            let start = bytes + buffer["byteOffset"].as_u64().unwrap_or(0) as usize;
            let count = buffer["byteLength"].as_u64().unwrap() as usize;
            let png = &glb[start..start + count];
            assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
            charts.push(png);
            finishes.push(film);
        }
        assert_eq!(finishes[0], finishes[1]);
        assert!(charts[0] != charts[1], "both eyes have the same markings");
    }

    #[test]
    fn a_young_body_keeps_the_matte_study_surface() {
        for (text, name) in [
            (EXAMPLE_CHILD, "Neutral anatomical inspection"),
            (EXAMPLE_ADULT, "Body skin"),
        ] {
            let body = Body::fit(&parse(text).unwrap()).unwrap();
            let frame = body.pose(&Pose::preset("stand").unwrap()).unwrap();
            let glb = body
                .figure(&[Sample { time_s: 0., frame }], true, 512)
                .unwrap();
            let doc = document(&glb);
            let primitive = &doc["meshes"][0]["primitives"][0];
            let material = &doc["materials"][primitive["material"].as_u64().unwrap() as usize];
            assert_eq!(material["name"], name);
            let painted = primitive["attributes"].get("COLOR_0").is_some();
            assert_eq!(painted, name == "Body skin");
            // Its images lie on coordinates of their own.
            let on_sheet = primitive["attributes"].get("TEXCOORD_1").is_some();
            assert_eq!(on_sheet, painted);
            assert_eq!(
                doc["images"].as_array().unwrap().len(),
                if painted { 7 } else { 5 }
            );
            check_eyes(&doc, &glb);
            let nails = doc["meshes"][1]["name"] == "nails";
            assert_eq!(nails, painted);
            let list = doc["materials"].as_array().unwrap();
            let last = if nails { "Nail plate" } else { name };
            assert_eq!(list[LAST]["name"], last);
        }
    }

    #[test]
    fn a_bent_figure_carries_its_correctives_in_the_new_order() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let mut pose = Pose::preset("stand").unwrap();
        pose.edit("knee=70").unwrap();
        let frame = body.pose(&pose).unwrap();
        let glb = body
            .figure(&[Sample { time_s: 0., frame }], true, 512)
            .unwrap();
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
