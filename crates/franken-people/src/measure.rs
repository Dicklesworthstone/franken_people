//! Tape measurements on the fitted, indexed surface. Crossing edges share a
//! topological key. A closed loop can still join the arms to the chest at
//! the axilla, so check the taut chest tape against both upper-arm axes.
use crate::{Body, Error, Frame, Point, Pose, Result, Side, math::*};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const Z: Point = [0., 0., 1.];
type Edge = [u32; 2];

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plane {
    pub origin_m: Point,
    pub normal: Point,
}

impl Plane {
    pub fn new(origin_m: Point, normal: Point) -> Result<Self> {
        let size = length(normal);
        if origin_m.iter().any(|x| !x.is_finite() || x.abs() > 1e4)
            || normal.iter().any(|x| !x.is_finite() || x.abs() > 1e6)
            || size < 1e-10
        {
            return Err(Error::new(
                "invalid_plane",
                "Expected a finite origin and nonzero plane normal",
                "Use --section 0,0,1 --normal 0,0,1 for a horizontal section at one metre.",
            ));
        }
        // Replaying a reported plane must not round its direction a second
        // time. Allow for the two three-term norms, reciprocal and product
        // in a normalization round trip. This affects only unit vectors,
        // never the half-open side test or the minimum length above.
        let normal = if (size - 1.).abs() <= 4. * f64::EPSILON {
            normal
        } else {
            mul(normal, 1. / size)
        };
        Ok(Self { origin_m, normal })
    }

    /// Return an orthonormal basis for 2D distances within the section.
    fn axes(&self) -> (Point, Point) {
        let guide = if self.normal[2].abs() > 0.8 {
            [0., 1., 0.]
        } else {
            Z
        };
        let x = unit(cross(guide, self.normal));
        (x, cross(self.normal, x))
    }
}

/// A section follows skin edges. A taut, non-compressing tape bridges concavities.
/// The first point is not repeated. Both lengths include the closing edge.
#[derive(Debug, Clone, Serialize)]
pub struct Ring {
    pub contour_m: f64,
    pub tape_m: f64,
    pub area_m2: f64,
    pub bounds_m: [Point; 2],
    pub contains_origin: bool,
    pub intersections: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub path_m: Vec<Point>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub taut_m: Vec<Point>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Section {
    pub plane: Plane,
    pub rings: Vec<Ring>,
    pub open_components: usize,
}

/// One arbitrary plane cut with the fit and the resolved posture that produced it.
/// A saved pose can differ between two documents for the same person.
#[derive(Debug, Clone, Serialize)]
pub struct SectionReport {
    pub schema: &'static str,
    pub id: String,
    pub model: &'static str,
    pub basis_sha256: &'static str,
    pub axes: &'static str,
    pub units: &'static str,
    pub frame: &'static str,
    pub posture: String,
    pub pose: Option<Pose>,
    pub section: Section,
    pub qualification: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct Tape {
    pub side: Option<Side>,
    pub name: String,
    pub plane: Plane,
    pub candidates: usize,
    pub method: &'static str,
    pub ring: Option<Ring>,
    pub reason: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Measurements {
    pub model: &'static str,
    pub basis_sha256: &'static str,
    pub schema: &'static str,
    pub id: String,
    pub posture: &'static str,
    pub values: BTreeMap<String, Option<f64>>,
    pub sections: Vec<Tape>,
    pub waist_vertex_indices: Vec<usize>,
    pub qualification: &'static str,
}

fn perimeter(p: &[Point]) -> f64 {
    p.iter()
        .zip(p.iter().cycle().skip(1))
        .map(|(&a, &b)| dist(a, b))
        .sum()
}

fn determinant(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn convex_hull(points: &[[f64; 2]]) -> Vec<usize> {
    let mut idx: Vec<_> = (0..points.len()).collect();
    idx.sort_by(|&i, &j| {
        points[i][0]
            .total_cmp(&points[j][0])
            .then(points[i][1].total_cmp(&points[j][1]))
    });
    idx.dedup_by(|a, b| points[*a] == points[*b]);
    let mut result = Vec::new();
    for _ in 0..2 {
        let start = result.len();
        for &i in &idx {
            let c = points[i];
            while result.len() >= start + 2 {
                let a: [f64; 2] = points[result[result.len() - 2]];
                let b: [f64; 2] = points[result[result.len() - 1]];
                if determinant([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]) > 0. {
                    break;
                }
                result.pop();
            }
            result.push(i);
        }
        result.pop();
        idx.reverse();
    }
    result
}

fn describe(plane: &Plane, mut path: Vec<Point>, paths: bool) -> Option<Ring> {
    let (u, v) = plane.axes();
    path.dedup_by(|a, b| dist(*a, *b) < 1e-12);
    if path.len() >= 2 && dist(path[0], path[path.len() - 1]) < 1e-12 {
        path.pop();
    }
    if path.len() < 3 {
        return None;
    }
    let flat: Vec<_> = path
        .iter()
        .map(|&p| {
            let x = sub(p, plane.origin_m);
            [dot(x, u), dot(x, v)]
        })
        .collect();
    let mut winding = 0;
    let mut area = 0.;
    for (&a, &b) in flat.iter().zip(flat.iter().cycle().skip(1)) {
        let c = determinant(a, b);
        area += c;
        if a[1] <= 0. && b[1] > 0. && c > 0. {
            winding += 1
        }
        if a[1] > 0. && b[1] <= 0. && c < 0. {
            winding -= 1
        }
    }
    if area.abs() < 1e-14 {
        return None;
    }
    let hull: Vec<_> = convex_hull(&flat).into_iter().map(|i| path[i]).collect();
    Some(Ring {
        contour_m: perimeter(&path),
        tape_m: perimeter(&hull),
        area_m2: area.abs() / 2.,
        bounds_m: bounds(&path),
        contains_origin: winding != 0,
        intersections: path.len(),
        path_m: if paths { path } else { vec![] },
        taut_m: if paths { hull } else { vec![] },
    })
}

pub(crate) fn slice(vertices: &[Point], faces: &[[u32; 3]], plane: Plane, paths: bool) -> Section {
    let signed: Vec<_> = vertices
        .iter()
        .map(|p| dot(sub(*p, plane.origin_m), plane.normal))
        .collect();
    let mut edges: BTreeMap<Edge, Vec<Edge>> = BTreeMap::new();
    // Half-open crossings treat vertices exactly in the plane consistently.
    for &[a, b, c] in faces {
        let negative = |i: u32| signed[i as usize] < 0.;
        let [s, t, u] = [negative(a), negative(b), negative(c)];
        if s == t && t == u {
            continue;
        }
        let (p, q, r) = if s == t {
            (c, a, b)
        } else if t == u {
            (a, b, c)
        } else {
            (b, c, a)
        };
        let e = [p.min(q), p.max(q)];
        let f = [p.min(r), p.max(r)];
        edges.entry(e).or_default().push(f);
        edges.entry(f).or_default().push(e);
    }
    let position = |[i, j]: Edge| {
        let (i, j) = (i as usize, j as usize);
        let a = signed[i];
        mix(vertices[i], vertices[j], a / (a - signed[j]))
    };
    let mut seen = BTreeSet::new();
    let mut rings = Vec::new();
    let mut open_components = 0;
    for &start in edges.keys() {
        if seen.contains(&start) {
            continue;
        }
        let mut points = Vec::new();
        let mut stack = vec![start];
        let mut closed = true;
        while let Some(key) = stack.pop() {
            if !seen.insert(key) {
                continue;
            }
            points.push(position(key));
            let adjacent = &edges[&key];
            closed &= adjacent.len() == 2;
            stack.extend(adjacent.iter().copied().filter(|k| !seen.contains(k)));
        }
        if !closed {
            open_components += 1;
        } else if let Some(ring) = describe(&plane, points, paths) {
            rings.push(ring);
        }
    }
    rings.sort_by(|a, b| b.area_m2.total_cmp(&a.area_m2));
    Section {
        plane,
        rings,
        open_components,
    }
}

impl Tape {
    /// A plane above an axillary saddle can cut one closed loop around the
    /// trunk and an arm. The origin test alone accepts that loop. Test the
    /// actual taut tape against the shoulder-to-elbow lines in the bind fit.
    fn chest(cut: Section, arms: [[Point; 2]; 2], paths: bool) -> Self {
        let mut tape = Self::select("chest_m".into(), cut);
        let Some(ring) = &mut tape.ring else {
            return tape;
        };
        let n = tape.plane.normal;
        for [shoulder, elbow] in arms {
            let span = dot(sub(elbow, shoulder), n);
            let offset = dot(sub(tape.plane.origin_m, shoulder), n);
            if span == 0. || !(0.0..=1.0).contains(&(offset / span)) {
                tape.ring = None;
                tape.reason = Some("upper_arm_axis_unavailable");
                return tape;
            }
            let point = mix(shoulder, elbow, offset / span);
            // convex_hull emits counterclockwise edges in the plane basis.
            let hull = &ring.taut_m;
            if hull
                .iter()
                .zip(hull.iter().cycle().skip(1))
                .all(|(&a, &b)| dot(cross(sub(b, a), sub(point, a)), n) >= 0.)
            {
                tape.ring = None;
                tape.reason = Some("chest_includes_arm");
                return tape;
            }
        }
        if !paths {
            ring.path_m = Vec::new();
            ring.taut_m = Vec::new();
        }
        tape
    }

    fn select(name: String, cut: Section) -> Self {
        let mut hits: Vec<_> = cut
            .rings
            .into_iter()
            .filter(|r| r.contains_origin)
            .collect();
        let n = hits.len();
        let reason = if cut.open_components > 0 {
            Some("open_contour")
        } else if n > 1 {
            Some("multiple_enclosing_contours")
        } else if n == 0 {
            Some("no_enclosing_contour")
        } else {
            None
        };
        let ring = if reason.is_none() { hits.pop() } else { None };
        Self {
            side: match name.split_once('.') {
                Some(("left", _)) => Some(Side::Left),
                Some(("right", _)) => Some(Side::Right),
                _ => None,
            },
            name,
            plane: cut.plane,
            candidates: n,
            method: "convex_hull_of_enclosing_section",
            ring,
            reason,
        }
    }
}

impl Body {
    /// Plane in the same world coordinates as the queried frame. Each ring
    /// is separate, including disconnected limbs and any enclosed cavities.
    pub fn section(&self, frame: &Frame, plane: &Plane, paths: bool) -> Result<Section> {
        let p = Plane::new(plane.origin_m, plane.normal)?;
        Ok(slice(&self.skin_frame(frame)?, self.triangles(), p, paths))
    }

    /// Slice the exact fitted coordinates used for reference measurements,
    /// without applying an identity palette or allocating a posed mesh.
    pub fn bind_section(&self, plane: &Plane, paths: bool) -> Result<Section> {
        let p = Plane::new(plane.origin_m, plane.normal)?;
        Ok(slice(&self.vertices, self.triangles(), p, paths))
    }

    /// For the reference posture read the same vertices as the named tapes.
    /// Applying an identity skin palette can round vertices across the plane.
    /// A posed cut retains both the caller's label and the actual controls.
    pub fn section_report(
        &self,
        plane: &Plane,
        paths: bool,
        posed: Option<(&str, Pose)>,
    ) -> Result<SectionReport> {
        let (frame, posture, pose, section) = match posed {
            Some((label, pose)) => {
                let section = self.section(&self.pose(&pose)?, plane, paths)?;
                ("posed", label, Some(pose), section)
            }
            None => (
                "fitted_bind",
                "fitted_bind",
                None,
                self.bind_section(plane, paths)?,
            ),
        };
        Ok(SectionReport {
            schema: "frankenpeople.section/1",
            id: self.person().id.clone(),
            model: self.report().model,
            basis_sha256: self.report().basis_sha256,
            axes: "X left, Y posterior, Z up",
            units: "m",
            frame,
            posture: posture.to_owned(),
            pose,
            section,
            qualification: "Synthetic surface cut. Each loop can include more than one body region.",
        })
    }

    /// A reproducible reference posture independent of any animation. Sites
    /// are defined by the fitted joint centers and waist indices, not by guessed
    /// constant adult heights. Read docs/measurements.md for the conventions.
    pub fn measure(&self, paths: bool) -> Result<Measurements> {
        self.measure_fields(paths, None)
    }
    pub(crate) fn measure_fields(
        &self,
        paths: bool,
        fields: Option<&[String]>,
    ) -> Result<Measurements> {
        let j = |i: usize| self.joints[i].head_m;
        let mid = |a, b| mix(j(a), j(b), 0.5);
        let mut out = Measurements {
            model: self.report.model,
            basis_sha256: self.report.basis_sha256,
            schema: "frankenpeople.measurements/1",
            id: self.person.id.clone(),
            posture: "fitted_bind",
            values: BTreeMap::new(),
            sections: Vec::new(),
            waist_vertex_indices: self.basis.waist.clone(),
            qualification: "Reference surface and estimated joint centers. Tape values are convex section perimeters in metres. No compression or garment ease.",
        };
        let mut scalar = |name: &str, x: f64| {
            out.values.insert(name.to_string(), Some(x));
        };
        scalar("height_m", self.report.height_m);
        scalar("mass_proxy_kg", self.report.mass_proxy_kg);
        scalar("waist_loop_m", self.report.waist_loop_m);
        scalar("leg_m", self.report.leg_length_m);
        scalar("shoulder_breadth_m", dist(j(50), j(76)));
        scalar("hip_breadth_m", dist(j(2), j(22)));
        scalar("hip_height_m", mid(2, 22)[2]);
        scalar("shoulder_height_m", mid(50, 76)[2]);
        scalar("torso_m", dist(mid(2, 22), mid(50, 76)));
        let mut specs = Vec::new();
        let waist = mul(
            self.basis
                .waist
                .iter()
                .map(|&i| self.vertices[i])
                .fold([0.; 3], add),
            1. / self.basis.waist.len() as f64,
        );
        for (name, origin) in [
            // Below the mandibular turn, above the shoulder flare.
            ("neck", mix(j(101), j(102), 0.38)),
            ("chest", mix(waist, mid(50, 76), 0.6)),
            ("waist", waist),
            ("hips", mid(2, 22)),
        ] {
            specs.push((format!("{name}_m"), origin, Z));
        }
        for (side, leg, arm) in [("left", 2, 50), ("right", 22, 76)] {
            let hip = j(leg);
            let knee = j(leg + 2);
            let ankle = j(leg + 4);
            let shoulder = j(arm);
            let elbow = j(arm + 2);
            let wrist = j(arm + 4);
            for (name, x) in [
                ("femoral_span", dist(hip, knee)),
                ("shank_span", dist(knee, ankle)),
                ("upper_arm_span", dist(shoulder, elbow)),
                ("forearm_span", dist(elbow, wrist)),
                ("arm", dist(shoulder, elbow) + dist(elbow, wrist)),
                ("knee_height", knee[2]),
                ("ankle_height", ankle[2]),
                ("hand_span", dist(wrist, self.joints[arm + 15].tail_m)),
            ] {
                scalar(&format!("{side}.{name}_m"), x);
            }
            for (name, a, b, fraction) in [
                ("thigh", hip, knee, 0.38),
                ("calf", knee, ankle, 0.32),
                ("ankle", knee, ankle, 0.90),
                ("upper_arm", shoulder, elbow, 0.52),
                ("forearm", elbow, wrist, 0.30),
                ("wrist", elbow, wrist, 0.94),
            ] {
                specs.push((format!("{side}.{name}_m"), mix(a, b, fraction), sub(a, b)));
            }
        }
        for (name, origin, normal) in specs {
            if fields.is_some_and(|keys| !keys.contains(&name)) {
                continue;
            }
            let plane = Plane::new(origin, normal)?;
            let chest = name == "chest_m";
            let cut = slice(&self.vertices, self.triangles(), plane, paths || chest);
            let tape = if chest {
                Tape::chest(cut, [[j(50), j(52)], [j(76), j(78)]], paths)
            } else {
                Tape::select(name, cut)
            };
            out.values
                .insert(tape.name.clone(), tape.ring.as_ref().map(|r| r.tape_m));
            out.sections.push(tape);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exported_plane_keeps_its_exact_direction() {
        for n in [[1., 1., 0.], [-2., 3., 1.], [0.1, -0.7, 0.2]] {
            for scale in [1e-9, 1., 3e5] {
                let p = Plane::new([0.01, 0.2, 1.3], mul(n, scale)).unwrap();
                assert!((length(p.normal) - 1.).abs() <= 4. * f64::EPSILON);
                let replay = Plane::new(p.origin_m, p.normal).unwrap();
                assert_eq!(p.normal, replay.normal);
            }
        }
        for x in [0., 1e-11, 1e7, f64::INFINITY, f64::NAN] {
            assert!(Plane::new([0.; 3], [x, 0., 0.]).is_err());
        }
    }

    #[test]
    fn scale_rotation_and_disconnected_cuts() {
        let v = vec![
            [-1., -1., -1.],
            [1., -1., -1.],
            [1., 1., -1.],
            [-1., 1., -1.],
            [-1., -1., 1.],
            [1., -1., 1.],
            [1., 1., 1.],
            [-1., 1., 1.],
        ];
        let f: Vec<[u32; 3]> = vec![
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        let plane = Plane::new([0.; 3], Z).unwrap();
        let first = slice(&v, &f, plane.clone(), true);
        assert_eq!(first.rings.len(), 1);
        assert_eq!(first.rings[0].tape_m, 8.);
        assert_eq!(first.rings[0].area_m2, 4.);
        assert_eq!(first.rings[0].contour_m, 8.);
        assert!(first.rings[0].contains_origin);
        let incomplete = slice(&v, &f[1..], plane.clone(), false);
        assert_eq!(incomplete.open_components, 1);
        assert!(incomplete.rings.is_empty());
        let rejected = Tape::select("waist_m".into(), incomplete);
        assert!(rejected.ring.is_none());
        assert_eq!(rejected.reason, Some("open_contour"));
        let mut nested = first.clone();
        nested.rings.push(first.rings[0].clone());
        let rejected = Tape::select("waist_m".into(), nested);
        assert!(rejected.ring.is_none());
        assert_eq!(rejected.reason, Some("multiple_enclosing_contours"));
        let outside = Plane::new([2., 0., 0.], Z).unwrap();
        let rejected = Tape::select("right.wrist_m".into(), slice(&v, &f, outside, false));
        assert_eq!(rejected.side, Some(Side::Right));
        assert!(rejected.ring.is_none());
        assert_eq!(rejected.reason, Some("no_enclosing_contour"));
        let q = axis([0.2, 0.4, 0.6], 60.);
        let d = [3.2, 0.7, -5.3];
        let vertices: Vec<_> = [0., 5.]
            .iter()
            .flat_map(|&x| {
                v.iter()
                    .map(move |&p| add(rot(q, mul(add(p, [x, 0., 0.]), 1.7)), d))
            })
            .collect();
        let faces: Vec<_> = f
            .iter()
            .copied()
            .chain(f.iter().map(|f| f.map(|i| i + 8)))
            .collect();
        let second = slice(&vertices, &faces, Plane::new(d, rot(q, Z)).unwrap(), false);
        assert_eq!(second.rings.len(), 2);
        assert_eq!(second.rings.iter().filter(|r| r.contains_origin).count(), 1);
        for r in second.rings {
            assert!((r.tape_m - 13.6).abs() < 1e-12);
            assert!((r.area_m2 - 11.56).abs() < 1e-12);
        }
        assert!(Plane::new(d, [0.; 3]).is_err());
    }
    #[test]
    fn tape_across_concavity() {
        let p = Plane::new([0.25, 0.4, 0.], Z).unwrap();
        let ring = describe(
            &p,
            vec![
                [0., 0., 0.],
                [1., 0., 0.],
                [1., 1., 0.],
                [0.5, 0.75, 0.],
                [0., 1., 0.],
            ],
            true,
        )
        .unwrap();
        assert_eq!(ring.tape_m, 4.);
        assert!(ring.contour_m > ring.tape_m);
        assert_eq!(ring.taut_m.len(), 4);
        assert!(ring.contains_origin);
    }
    #[test]
    fn chest_rejects_an_arm_in_a_single_closed_contour() {
        let cut = || {
            let plane = Plane::new([0.; 3], Z).unwrap();
            let path = vec![[-1., -1., 0.], [1., -1., 0.], [1., 1., 0.], [-1., 1., 0.]];
            Section {
                rings: vec![describe(&plane, path, true).unwrap()],
                open_components: 0,
                plane,
            }
        };
        let arm = |x| [[x, 0., 1.], [2. * x, 0., -1.]];
        for paths in [false, true] {
            let valid = Tape::chest(cut(), [arm(0.8), arm(-0.8)], paths);
            let ring = valid.ring.unwrap();
            assert_eq!(ring.tape_m, 8.);
            assert_eq!(!ring.path_m.is_empty(), paths);
            assert_eq!(!ring.taut_m.is_empty(), paths);
            for arms in [[arm(0.5), arm(-0.8)], [arm(0.8), arm(-0.5)]] {
                let bad = Tape::chest(cut(), arms, paths);
                assert_eq!(bad.candidates, 1);
                assert_eq!(bad.reason, Some("chest_includes_arm"));
                assert!(bad.ring.is_none());
            }
            let missing = Tape::chest(cut(), [arm(0.8), [[0.; 3]; 2]], paths);
            assert_eq!(missing.reason, Some("upper_arm_axis_unavailable"));
            assert!(missing.ring.is_none());
        }
    }

    #[test]
    fn measurements_on_real_bodies() {
        for name in [
            crate::EXAMPLE_ADULT,
            crate::EXAMPLE_CHILD,
            crate::EXAMPLE_MUSCULAR,
            "26y woman 165cm 60kg",
            "8y boy 128cm 26kg",
        ] {
            let b = Body::fit(&crate::parse(name).unwrap()).unwrap();
            let m = b.measure(true).unwrap();
            println!(
                "{name} {:?} {:?}",
                m.values,
                m.sections
                    .iter()
                    .filter(|s| s.reason.is_some())
                    .map(|s| (&s.name, s.reason))
                    .collect::<Vec<_>>()
            );
            assert_eq!(m.sections.len(), 16);
            let chest = b.measure_fields(false, Some(&["chest_m".into()])).unwrap();
            assert_eq!(chest.values["chest_m"], m.values["chest_m"]);
            assert_eq!(chest.sections.len(), 1);
            let ring = chest.sections[0].ring.as_ref().unwrap();
            assert!(ring.path_m.is_empty() && ring.taut_m.is_empty());
            for t in &m.sections {
                if let Some(r) = &t.ring {
                    assert!(r.tape_m <= r.contour_m + 1e-10 && r.area_m2 > 0. && r.tape_m > 0.);
                    assert!(
                        r.path_m
                            .iter()
                            .all(|p| dot(sub(*p, t.plane.origin_m), t.plane.normal).abs() < 1e-9)
                    );
                    assert_eq!(m.values[&t.name], Some(r.tape_m));
                    let replay = b.bind_section(&t.plane, true).unwrap();
                    assert_eq!(replay.plane.normal, t.plane.normal);
                    let mut rings = replay.rings.iter().filter(|r| r.contains_origin);
                    let ring = rings.next().unwrap();
                    assert!(rings.next().is_none());
                    assert!(
                        ring.path_m == r.path_m && ring.taut_m == r.taut_m,
                        "{}",
                        t.name
                    );
                    assert_eq!(ring.tape_m, r.tape_m);
                } else {
                    assert!(t.reason.is_some() && m.values[&t.name].is_none());
                }
            }
            for key in [
                "neck_m",
                "chest_m",
                "waist_m",
                "hips_m",
                "left.thigh_m",
                "right.thigh_m",
                "left.upper_arm_m",
                "right.calf_m",
            ] {
                assert!(m.values[key].is_some(), "{name} {key}");
            }
        }
    }
}
