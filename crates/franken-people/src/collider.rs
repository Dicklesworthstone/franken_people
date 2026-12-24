//! Fine contact surface and a deterministic triangle hierarchy. Negative distance
//! means non-zero oriented winding along a +Y ray. A folded or self-intersecting
//! pose can change that classification, so the signed winding is reported too.
use crate::{Body, Error, Frame, Point, Result, bounded, math::*};
use serde::Serialize;

#[derive(Debug, Serialize, Clone)]
pub struct Contact {
    pub query_m: Point,
    pub closest_m: Point,
    pub normal: Point,
    pub signed_distance_m: f64,
    pub winding: i32,
    pub triangle: usize,
    pub barycentric: Point,
    pub dominant_joint: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct Containment {
    pub method: &'static str,
    pub vertices: usize,
    pub tested: usize,
    pub outside: usize,
    pub ambiguous: usize,
    pub largest_escape_m: f64,
    pub worst_vertex: Option<usize>,
}

struct Node {
    bbox: [Point; 2],
    range: std::ops::Range<usize>,
    children: Option<[usize; 2]>,
}
/// Skin only. Decoration and painted clothing never generate false contact.
pub struct Collider<'a> {
    body: &'a Body,
    pose_sha256: String,
    vertices: Vec<Point>,
    order: Vec<usize>,
    nodes: Vec<Node>,
}
struct Hit {
    face: usize,
    d2: f64,
    position: Point,
    weights: Point,
}

fn box_distance([lo, hi]: [Point; 2], p: Point) -> f64 {
    (0..3)
        .map(|i| (p[i] - p[i].clamp(lo[i], hi[i])).powi(2))
        .sum()
}

fn segment(p: Point, a: Point, b: Point) -> f64 {
    let e = sub(b, a);
    (dot(e, sub(p, a)) / dot(e, e).max(1e-28)).clamp(0., 1.)
}
pub(crate) fn closest(p: Point, v: [Point; 3]) -> (Point, Point) {
    let [a, b, c] = v;
    let ab = sub(b, a);
    let ac = sub(c, a);
    let w = sub(p, a);
    let n = cross(ab, ac);
    let denom = dot(n, n);
    if denom > 1e-28 {
        let y = dot(cross(w, ac), n) / denom;
        let z = dot(cross(ab, w), n) / denom;
        if y >= 0. && z >= 0. && y + z <= 1. {
            return (add(a, add(mul(ab, y), mul(ac, z))), [1. - y - z, y, z]);
        }
    }
    let mut result = (a, [1., 0., 0.]);
    let mut best = f64::INFINITY;
    for i in 0..3 {
        let j = (i + 1) % 3;
        let t = segment(p, v[i], v[j]);
        let x = mix(v[i], v[j], t);
        let e = sub(x, p);
        let d2 = dot(e, e);
        if d2 < best {
            best = d2;
            let mut weights = [0.; 3];
            weights[i] = 1. - t;
            weights[j] = t;
            result = (x, weights);
        }
    }
    result
}

// Signed intersections. The top-left rule gives a shared edge exactly one
// owner in the projected tessellation, even at axis-aligned boundaries.
fn crossing([a, mut b, mut c]: [Point; 3], p: Point) -> i32 {
    let orient = |u: Point, v: Point, w: Point| {
        (v[0] - u[0]) * (w[2] - u[2]) - (v[2] - u[2]) * (w[0] - u[0])
    };
    let det = orient(a, b, c);
    if det.abs() < 1e-22 {
        return 0;
    }
    if det < 0. {
        std::mem::swap(&mut b, &mut c);
    }
    let mut depth = 0.;
    for (v, w, u) in [(b, c, a), (c, a, b), (a, b, c)] {
        let d = orient(v, w, p);
        let owns = w[2] > v[2] || w[2] == v[2] && w[0] < v[0];
        if d < 0. || d == 0. && !owns {
            return 0;
        }
        depth += u[1] * d;
    }
    if depth <= p[1] * det.abs() {
        0
    } else if det < 0. {
        1
    } else {
        -1
    }
}

impl Body {
    pub fn collider(&self, frame: &Frame) -> Result<Collider<'_>> {
        let vertices = self.skin_frame(frame)?;
        let mut result = Collider {
            body: self,
            pose_sha256: crate::site::pose_digest(frame),
            vertices,
            order: (0..self.triangles().len()).collect(),
            nodes: Vec::new(),
        };
        let centers = self
            .triangles()
            .iter()
            .map(|&tri| {
                let [a, b, c] = tri.map(|j| result.vertices[j as usize]);
                mul(add(a, add(b, c)), 1. / 3.)
            })
            .collect::<Vec<_>>();
        result.build(&centers, 0..self.triangles().len());
        Ok(result)
    }
}
impl Collider<'_> {
    pub fn vertices(&self) -> &[Point] {
        &self.vertices
    }
    pub fn triangles(&self) -> &[[u32; 3]] {
        self.body.triangles()
    }
    pub fn bounds_m(&self) -> [Point; 2] {
        self.nodes[0].bbox
    }
    pub fn body_id(&self) -> &str {
        &self.body.person.id
    }
    fn triangle(&self, k: usize) -> [Point; 3] {
        self.triangles()[k].map(|i| self.vertices[i as usize])
    }
    fn build(&mut self, c: &[Point], range: std::ops::Range<usize>) -> usize {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for &k in &self.order[range.clone()] {
            for p in self.triangle(k) {
                for i in 0..3 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
            }
        }
        let id = self.nodes.len();
        self.nodes.push(Node {
            bbox: [lo, hi],
            range: range.clone(),
            children: None,
        });
        if range.len() > 8 {
            let spread = sub(hi, lo);
            let axis = (0..3)
                .max_by(|&i, &j| spread[i].total_cmp(&spread[j]))
                .unwrap_or(0);
            let n = range.len() / 2;
            self.order[range.clone()].select_nth_unstable_by(n, |&a, &b| {
                c[a][axis].total_cmp(&c[b][axis]).then(a.cmp(&b))
            });
            let mid = range.start + n;
            let left = self.build(c, range.start..mid);
            let right = self.build(c, mid..range.end);
            self.nodes[id].children = Some([left, right]);
        }
        id
    }
    fn nearest(&self, id: usize, p: Point, hit: &mut Hit) {
        let node = &self.nodes[id];
        if box_distance(node.bbox, p) > hit.d2 {
            return;
        }
        if let Some([a, b]) = node.children {
            let pair = if box_distance(self.nodes[a].bbox, p) <= box_distance(self.nodes[b].bbox, p)
            {
                [a, b]
            } else {
                [b, a]
            };
            for k in pair {
                self.nearest(k, p, hit);
            }
            return;
        }
        for &face in &self.order[node.range.clone()] {
            let (position, weights) = closest(p, self.triangle(face));
            let e = sub(position, p);
            let d2 = dot(e, e);
            if d2 < hit.d2 || d2 == hit.d2 && face < hit.face {
                *hit = Hit {
                    face,
                    d2,
                    position,
                    weights,
                };
            }
        }
    }
    fn winding(&self, id: usize, p: Point) -> i32 {
        let node = &self.nodes[id];
        let [lo, hi] = node.bbox;
        if p[0] < lo[0] || p[0] > hi[0] || p[2] < lo[2] || p[2] > hi[2] || p[1] > hi[1] {
            return 0;
        }
        if let Some([a, b]) = node.children {
            return self.winding(a, p) + self.winding(b, p);
        }
        self.order[node.range.clone()]
            .iter()
            .map(|&k| crossing(self.triangle(k), p))
            .sum()
    }
    fn hit(&self, p: Point) -> Hit {
        let mut h = Hit {
            face: 0,
            d2: f64::INFINITY,
            position: [0.; 3],
            weights: [0.; 3],
        };
        self.nearest(0, p, &mut h);
        h
    }
    /// Acquire a site once. A radius r can change either distance by r,
    /// so all triangles within 2r of the nearest distance can compete.
    /// At zero or unspecified uncertainty still retain numerical seam ties.
    pub fn capture_site(
        &self,
        p: Point,
        uncertainty_m: Option<f64>,
    ) -> Result<crate::site::Capture> {
        use crate::site::{Candidate, Capture};
        for x in p {
            bounded("point_m", x, -10000., 10000.)?;
        }
        let radius = bounded("uncertainty_m", uncertainty_m.unwrap_or(0.), 0., 10000.)?;
        let first = self.hit(p).d2.sqrt();
        let roundoff = 64. * f64::EPSILON * (length(p) + first + 1.);
        let limit = first + 2. * radius + roundoff;
        let mut pending = vec![0];
        let mut candidates = Vec::new();
        while let Some(index) = pending.pop() {
            let node = &self.nodes[index];
            if box_distance(node.bbox, p) > limit * limit {
                continue;
            }
            if let Some(children) = node.children {
                pending.extend(children);
                continue;
            }
            for &triangle in &self.order[node.range.clone()] {
                let (q, mut barycentric) = closest(p, self.triangle(triangle));
                let distance_m = dist(q, p);
                if distance_m <= limit {
                    // At the exact edge, (1-y)-z can round below zero
                    // although the projected point passed y+z <= 1.
                    if barycentric[0] < 0. && barycentric[1] + barycentric[2] <= 1. {
                        barycentric[0] = 1. - (barycentric[1] + barycentric[2]);
                    }
                    candidates.push(Candidate {
                        triangle,
                        barycentric,
                        distance_m,
                    });
                }
            }
        }
        // Pick a deterministic patch owner at a shared edge. Keep true
        // near-ties separate from coincident facets.
        candidates.sort_unstable_by_key(|hit| hit.triangle);
        let owner = candidates
            .iter()
            .position(|h| h.distance_m <= first + roundoff)
            .ok_or_else(|| {
                Error::new(
                    "site_search",
                    "No finite closest triangle",
                    "Check the posed surface.",
                )
            })?;
        let hit = candidates.remove(owner);
        let site = self
            .body
            .material_site(hit.triangle, hit.barycentric, uncertainty_m)?;
        let closest_m = crate::site::blend(self.triangle(hit.triangle), hit.barycentric);
        Ok(Capture {
            coordinate_frame: crate::site::FRAME,
            pose_sha256: self.pose_sha256.clone(),
            query_m: p,
            closest_m,
            distance_m: hit.distance_m,
            site,
            alternatives: candidates,
        })
    }

    pub fn query(&self, p: Point) -> Result<Contact> {
        for x in p {
            bounded("point_m", x, -10000., 10000.)?;
        }
        let h = self.hit(p);
        let [a, b, c] = self.triangle(h.face);
        let normal = unit(cross(sub(b, a), sub(c, a)));
        let mut joint = [0.; crate::JOINTS];
        for (&i, t) in self.triangles()[h.face].iter().zip(h.weights) {
            let skin = &self.body.skin()[i as usize];
            for (&j, &w) in skin.joints.iter().zip(&skin.weights) {
                joint[j as usize] += w * t;
            }
        }
        let index = (0..joint.len())
            .max_by(|&i, &j| joint[i].total_cmp(&joint[j]))
            .unwrap_or(0);
        let winding = self.winding(0, p);
        Ok(Contact {
            query_m: p,
            closest_m: h.position,
            normal,
            triangle: h.face,
            barycentric: h.weights,
            winding,
            signed_distance_m: if winding != 0 {
                -h.d2.sqrt()
            } else {
                h.d2.sqrt()
            },
            dominant_joint: self.body.joints[index].name.clone(),
        })
    }
    /// Test the complete point set or a deterministic uniform index sample.
    /// This tests vertices, not every point of the continuous triangle surface.
    pub fn containment(&self, points: &[Point], budget: usize) -> Result<Containment> {
        if points.is_empty() || budget == 0 {
            return Err(Error::new(
                "usage",
                "Containment requires a nonempty sample",
                "Supply at least one point and a positive budget.",
            ));
        }
        let k = budget.min(points.len());
        let mut result = Containment {
            method: "oriented_y_ray_at_vertices",
            vertices: points.len(),
            tested: k,
            outside: 0,
            ambiguous: 0,
            largest_escape_m: 0.,
            worst_vertex: None,
        };
        for j in 0..k {
            let index = j * points.len() / k;
            let p = points[index];
            for x in p {
                bounded("point_m", x, -10000., 10000.)?;
            }
            match self.winding(0, p) {
                0 => {
                    let d = self.hit(p).d2.sqrt();
                    if d > 1e-7 {
                        result.outside += 1;
                        if d > result.largest_escape_m {
                            result.largest_escape_m = d;
                            result.worst_vertex = Some(index);
                        }
                    }
                }
                1 => {}
                _ => result.ambiguous += 1,
            }
        }
        Ok(result)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, Pose, parse};
    #[test]
    fn shared_edges_and_degenerate_triangles() {
        let v = [[0., 1., 0.], [0., 1., 1.], [1., 1., 1.], [1., 1., 0.]];
        let p = [0.5, 0., 0.5];
        assert_eq!(
            crossing([v[0], v[1], v[2]], p) + crossing([v[0], v[2], v[3]], p),
            1
        );
        assert_eq!(closest(p, [v[0]; 3]).0, v[0]);
    }
    #[test]
    fn query_agrees_with_exhaustive_search() {
        for desc in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let frame = b.pose(&Pose::preset("stand").unwrap()).unwrap();
            let c = b.collider(&frame).unwrap();
            let hip = frame.heads()[2];
            let outer = add(hip, [0.8, 0., 0.]);
            assert_eq!(c.query(hip).unwrap().winding, 1);
            assert!(c.query(outer).unwrap().signed_distance_m > 0.);
            let test = c.containment(&[hip, outer], 10).unwrap();
            assert_eq!(
                (test.tested, test.outside, test.worst_vertex),
                (2, 1, Some(1))
            );
            for p in [
                hip,
                outer,
                frame.heads()[103],
                frame.heads()[52],
                c.vertices()[201],
            ] {
                let r = c.query(p).unwrap();
                let exact = (0..c.triangles().len())
                    .map(|i| dist(closest(p, c.triangle(i)).0, p))
                    .fold(f64::INFINITY, f64::min);
                assert!((r.signed_distance_m.abs() - exact).abs() < 1e-10);
                assert!((r.barycentric.iter().sum::<f64>() - 1.).abs() < 1e-10);
            }
            assert!(c.query([f64::NAN; 3]).is_err());
        }
    }
}
