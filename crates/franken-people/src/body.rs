//! Continuous interpolation, bounded fitting, and rig construction.
use crate::{
    Error, Legs, Person, Point, Request, Result, Sex,
    basis::{BASIS_SHA256, Basis, Influence, JOINTS, POINTS, VERTICES},
    math::{bounds, dist, mix, volume},
};
use serde::Serialize;

const DENSITY: f64 = 980.;
pub const MODEL_VERSION: &str = "frankenpeople.body/1";

#[derive(Debug, Clone, Serialize)]
pub struct Joint {
    pub name: String,
    pub parent: Option<usize>,
    pub head_m: Point,
    pub tail_m: Point,
}

#[derive(Debug, Clone, Serialize)]
pub struct FitReport {
    pub model: &'static str,
    pub basis_sha256: &'static str,
    pub vertices: usize,
    pub triangles: usize,
    pub joints: usize,
    pub height_m: f64,
    pub height_error_m: f64,
    pub volume_m3: f64,
    pub density_assumption_kg_m3: f64,
    pub mass_proxy_kg: f64,
    pub mass_error_kg: f64,
    pub leg_length_m: f64,
    pub leg_fraction: f64,
    pub waist_loop_m: f64,
    pub age_control: f64,
    pub muscle_control: f64,
    pub muscle_source: &'static str,
    pub weight_control: f64,
    pub transverse_correction: f64,
    pub warnings: Vec<&'static str>,
}

/// Shape, rest rig and immutable skin weights. No numerics are fitted in a consumer.
#[derive(Clone)]
pub struct Body {
    pub(crate) appearance: crate::Appearance,
    pub(crate) person: Person,
    pub(crate) report: FitReport,
    pub(crate) basis: &'static Basis,
    pub(crate) vertices: Vec<Point>,
    pub(crate) joints: Vec<Joint>,
}

fn age_control(age: f64) -> f64 {
    // Artistic maturity curve. Distinct from measured growth and pubertal stage.
    let knots = [
        (0., 0.),
        (1., 0.05),
        (4., 0.215),
        (11., 0.415),
        (16., 0.67),
        (18., 0.77),
        (64., 0.83),
        (110., 1.),
    ];
    for pair in knots.windows(2) {
        let [(a, x), (b, y)] = [pair[0], pair[1]];
        if age <= b {
            return x + (age - a) / (b - a) * (y - x);
        }
    }
    1.
}
fn muscle(r: &Request) -> (f64, &'static str) {
    match (r.muscularity, r.body_fat_percent) {
        (Some(c), _) => (c, "explicit"),
        (None, Some(f)) if r.age_years >= 18. => {
            let mid = match r.sex {
                Sex::Male => 20.,
                Sex::Female => 28.,
            };
            (
                (0.5 + (mid - f) * 0.034).clamp(0.08, 0.96),
                "adult_fat_heuristic",
            )
        }
        _ => (0.5, "neutral"),
    }
}
fn pair(x: f64, n: usize) -> [(usize, f64); 2] {
    let z = x * (n - 1) as f64;
    let k = (z as usize).min(n - 2);
    let t = z - k as f64;
    [(k, 1. - t), (k + 1, t)]
}

fn anchors(b: &Basis, r: &Request, age: f64, muscle: f64) -> [Vec<Point>; 3] {
    let group = if r.sex == Sex::Male { 0 } else { 36 };
    let mut offsets = vec![[0.; 3]; POINTS];
    let c = r.build;
    // Keep local changes proportional during growth. Preserve stature in the later fit.
    let leg = match r.legs {
        Legs::Long => 0.5,
        Legs::Average => 0.,
        Legs::Short => -0.5,
    };
    let growth = (0.36 + age * 0.89).min(1.);
    for (i, x) in [
        leg,
        leg,
        c.arms,
        c.arms,
        c.waist,
        c.hips,
        c.shoulders,
        c.chest,
        c.calf,
        c.thigh,
        c.neck,
        c.torso,
    ]
    .into_iter()
    .enumerate()
    {
        b.accumulate(
            &mut offsets,
            72 + 2 * i + usize::from(x < 0.),
            growth * x.abs(),
        );
    }
    std::array::from_fn(|w| {
        let mut frame = offsets.clone();
        for (i, a) in pair(age, 4) {
            for (j, m) in pair(muscle, 3) {
                b.accumulate(&mut frame, group + 9 * i + 3 * j + w, a * m);
            }
        }
        frame
    })
}

fn scaled_mass(b: &Basis, points: &[Point], height: f64) -> f64 {
    let v = &points[..VERTICES];
    let [min, max] = bounds(v);
    DENSITY * volume(v, &b.faces) * (height / (max[2] - min[2])).powi(3)
}

/// Intersect a horizontal plane with the central body. Keep appendages
/// out of the waist and thorax measurements and return physical extrema.
pub(crate) fn axial_extent(b: &Basis, v: &[Point], z: f64, window: f64) -> Option<[f64; 3]> {
    let (mut x, mut front, mut back) = (0_f64, f64::INFINITY, f64::NEG_INFINITY);
    for face in &b.faces {
        let [a, b1, c] = face.map(usize::from);
        let at = |i: usize| v[i][2] >= z;
        if at(a) == at(b1) && at(a) == at(c) {
            continue;
        }
        for (i, j) in [(a, b1), (b1, c), (c, a)] {
            if at(i) == at(j) {
                continue;
            }
            let [px, py, _] = mix(v[i], v[j], (z - v[i][2]) / (v[j][2] - v[i][2]));
            let is_arm = |k: usize| matches!(b.influences[k].joints[0],50..=73|76..=99);
            if !is_arm(i) && !is_arm(j) {
                x = x.max(px.abs());
            }
            if px.abs() <= window {
                front = front.min(py);
                back = back.max(py);
            }
        }
    }
    (x > 0. && back > front).then_some([x, front, back])
}

/// The authored femur pivots lie laterally in the thighs. Place the
/// rotation center using the corresponding reference skin section and
/// femoral head. An individual hip centre cannot be measured this way.
fn hip_pivots(b: &Basis, v: &[Point], joints: &mut [Joint], height: f64) {
    let z = 0.5 * (joints[2].head_m[2] + joints[22].head_m[2]);
    let Some([half, front, back]) = axial_extent(b, v, z, height * 0.06) else {
        return;
    };
    let old = 0.5 * (joints[2].head_m[0] - joints[22].head_m[0]).abs();
    let span = (half * 83.84 / 164.).clamp(old * 0.70, old * 0.96);
    let y = front + (back - front) * (181. - 79.28) / 223.;
    for (i, sign) in [(2, 1.), (22, -1.)] {
        let point = &mut joints[i].head_m;
        point[0] = sign * span;
        point[1] = y.clamp(point[1] - height * 0.026, point[1] + height * 0.026);
        let p = *point;
        joints[i - 1].tail_m = p;
    }
}

fn weight_fit(
    b: &Basis,
    shapes: &[Vec<Point>; 3],
    person: &Person,
) -> Result<(Vec<Point>, f64, f64)> {
    let h = person.height_m;
    let target = person.request.mass_kg;
    let masses = shapes.each_ref().map(|p| scaled_mass(b, p, h));
    if masses.iter().any(|&v| v <= 0. || !v.is_finite()) {
        return Err(Error::new(
            "infeasible",
            "Shape does not have positive volume",
            "Reduce local shape controls.",
        ));
    }
    let mut best = 0;
    for i in 1..3 {
        if (masses[i] - target).abs() < (masses[best] - target).abs() {
            best = i;
        }
    }
    let mut fitted = shapes[best].clone();
    let mut weight = best as f64 / 2.;
    let mut mass = masses[best];
    // Bracket inside each piece of the shape grid. Height normalization makes
    // mass nonlinear. Keep the nearest endpoint if there is no sign change.
    for k in 0..2 {
        if (masses[k] - target) * (masses[k + 1] - target) >= 0. {
            continue;
        }
        let (mut a, mut lo, mut z, mut hi) = (0., masses[k], 1., masses[k + 1]);
        for _ in 0..8 {
            let t = a + (z - a) * ((target - lo) / (hi - lo)).clamp(0.01, 0.99);
            for (i, p) in fitted.iter_mut().enumerate() {
                *p = mix(shapes[k][i], shapes[k + 1][i], t);
            }
            mass = scaled_mass(b, &fitted, h);
            weight = (k as f64 + t) * 0.5;
            if (mass - target).abs() < 1e-6 {
                break;
            }
            if (mass - target) * (lo - target) > 0. {
                a = t;
                lo = mass;
            } else {
                z = t;
                hi = mass;
            }
        }
        break;
    }
    // After imposing stature, the determinant of an XY correction is s².
    let s = (target / mass).sqrt();
    if !(0.75..=1.32).contains(&s) {
        return Err(Error::new(
            "infeasible",
            format!("Required transverse scale {s:.3} is outside 0.75..=1.32"),
            "Check mass and height units or use a less extreme shape. This basis cannot represent the requested combination.",
        ));
    }
    Ok((fitted, weight, s))
}

impl Body {
    /// Resolve the original measurements once. All outputs share this same geometry.
    pub fn fit(request: &Request) -> Result<Self> {
        let person = request.resolve()?;
        let basis = Basis::get()?;
        let r = &person.request;
        let age = age_control(r.age_years);
        let (muscle_control, muscle_source) = muscle(r);
        let grid = anchors(basis, r, age, muscle_control);
        let (mut points, weight_control, transverse) = weight_fit(basis, &grid, &person)?;
        let [min, max] = bounds(&points[..VERTICES]);
        let scale = person.height_m / (max[2] - min[2]);
        for p in &mut points {
            *p = [
                p[0] * scale * transverse,
                p[1] * scale * transverse,
                (p[2] - min[2]) * scale,
            ];
        }
        let mut joints: Vec<_> = (0..JOINTS)
            .map(|i| Joint {
                name: basis.names[i].clone(),
                parent: basis.parents[i],
                head_m: points[VERTICES + i],
                tail_m: points[VERTICES + JOINTS + i],
            })
            .collect();
        points.truncate(VERTICES);
        hip_pivots(basis, &points, &mut joints, person.height_m);
        let [min, max] = bounds(&points);
        let height = max[2] - min[2];
        let v = volume(&points, &basis.faces);
        let proxy = v * DENSITY;
        let leg = ([2usize, 22]
            .into_iter()
            .map(|i| {
                let at = |j: usize| joints[j].head_m;
                dist(at(i), at(i + 2)) + dist(at(i + 2), at(i + 4))
            })
            .sum::<f64>())
            * 0.5;
        let waist = basis
            .waist
            .iter()
            .zip(basis.waist.iter().cycle().skip(1))
            .map(|(&i, &j)| dist(points[i], points[j]))
            .sum();
        let mut warnings = vec![
            "uniform_density_mass_proxy",
            "artistic_shape_prior",
            "estimated_hip_centers",
        ];
        if r.age_years < 18. {
            warnings.push("developmental_anatomy_unvalidated");
        }
        if (transverse - 1.).abs() > 0.02 {
            warnings.push("transverse_correction_changes_breadth_and_reach");
        }
        if r.body_fat_percent.is_some() {
            warnings.push("requested_composition_is_not_a_tissue_measurement");
        }
        let report = FitReport {
            model: MODEL_VERSION,
            basis_sha256: BASIS_SHA256,
            vertices: points.len(),
            triangles: basis.faces.len(),
            joints: joints.len(),
            height_m: height,
            height_error_m: height - person.height_m,
            volume_m3: v,
            density_assumption_kg_m3: DENSITY,
            mass_proxy_kg: proxy,
            mass_error_kg: proxy - r.mass_kg,
            leg_length_m: leg,
            leg_fraction: leg / height,
            waist_loop_m: waist,
            age_control: age,
            muscle_control,
            muscle_source,
            weight_control,
            transverse_correction: transverse,
            warnings,
        };
        Ok(Self {
            appearance: crate::Appearance::default(),
            person,
            report,
            basis,
            vertices: points,
            joints,
        })
    }

    pub fn person(&self) -> &Person {
        &self.person
    }
    pub fn report(&self) -> &FitReport {
        &self.report
    }
    pub fn vertices(&self) -> &[Point] {
        &self.vertices
    }
    pub fn triangles(&self) -> &[[u16; 3]] {
        &self.basis.faces
    }
    pub fn skin(&self) -> &[Influence] {
        &self.basis.influences
    }
    pub fn joints(&self) -> &[Joint] {
        &self.joints
    }
    pub fn index(&self, name: &str) -> Result<usize> {
        if let Some((side, key)) = name.split_once('.')
            && matches!(side, "left" | "right")
        {
            let prefix = match key {
                "hip" => Some("upperleg01"),
                "knee" => Some("lowerleg01"),
                "ankle" => Some("foot"),
                "shoulder" => Some("upperarm01"),
                "elbow" => Some("lowerarm01"),
                "wrist" => Some("wrist"),
                "toes" => Some("toe1-1"),
                "thumb" => Some("finger1-1"),
                "index" => Some("finger2-1"),
                "middle" => Some("finger3-1"),
                "ring" => Some("finger4-1"),
                "little" => Some("finger5-1"),
                _ => None,
            };
            if let Some(j) = prefix {
                return self.index(&format!("{j}.{}", if side == "left" { "L" } else { "R" }));
            }
        }
        self.basis
            .names
            .iter()
            .position(|s| s == name)
            .ok_or_else(|| {
                Error::new(
                    "unknown_joint",
                    format!("Unknown joint {name:?}"),
                    "Try people joints --example adult --json, or choose --name left.ankle or --name lowerleg01.L.",
                )
            })
    }
    pub fn joint(&self, name: &str) -> Result<&Joint> {
        Ok(&self.joints[self.index(name)?])
    }
    pub fn rest_normals(&self) -> Vec<Point> {
        crate::math::normals(&self.vertices, self.triangles())
    }
}
