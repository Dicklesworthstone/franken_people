//! Fit and bind one original Sculta construction.
use crate::{
    Error, Person, Point, Request, Result, Sex,
    basis::{BASIS_SHA256, Basis, Influence, Region},
    math::{bounds, dist, volume},
    shape::{Shape, smooth},
    skeleton::Skeleton,
};
use serde::Serialize;

pub(crate) const DENSITY: f64 = 980.;
pub const MODEL_VERSION: &str = "frankenpeople.body/17.1";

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
    pub adult_form: Option<Sex>,
    pub adult_form_weight: f64,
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
    pub(crate) shape: Shape,
    pub(crate) skeleton: Skeleton,
    pub(crate) basis: &'static Basis,
    folds: Option<std::sync::Arc<[Influence]>>,
    pub(crate) bends: std::sync::Arc<crate::flexion::Bends>,
    pub(crate) stance: std::sync::Arc<std::sync::OnceLock<crate::balance::Stance>>,
    pub(crate) touching: std::sync::Arc<std::sync::OnceLock<[crate::grip::Touching; 2]>>,
    pub(crate) vertices: Vec<Point>,
    pub(crate) joints: Vec<Joint>,
}

fn muscle(r: &Request) -> (f64, &'static str) {
    match (r.muscularity, r.body_fat_percent) {
        (Some(c), _) => (c, "explicit"),
        (None, Some(f)) if r.age_years > 18. => {
            let mid = match r.sex {
                Sex::Male => 20.,
                Sex::Female => 28.,
            };
            // Ease in the adult heuristic. Never jump a waist or a shoulder
            // across the age boundary when the inputs vary continuously.
            let adult = (0.5 + (mid - f) * 0.034).clamp(0.08, 0.96);
            (
                0.5 + (adult - 0.5) * smooth(r.age_years, 18., 21.),
                "adult_fat_heuristic",
            )
        }
        _ => (0.5, "neutral"),
    }
}
impl Body {
    /// Resolve the original measurements once. All outputs share this same geometry.
    pub fn fit(request: &Request) -> Result<Self> {
        let person = request.resolve()?;
        let basis = Basis::get()?;
        let r = &person.request;
        let (muscle_control, muscle_source) = muscle(r);
        let mut shape = Shape::new(&person, muscle_control, basis);
        let age = r.age_years;
        let points = shape.fit(basis, r.mass_kg / DENSITY)?;
        let transverse = shape.transverse;
        let weight_control = transverse;
        let skeleton = Skeleton::new(shape, &person, basis)?;
        let mut joints: Vec<Joint> = basis
            .joints
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let reg = Region::joint(i);
                // The collarbone ends in the shoulder, which moves with the skin.
                let place = |p| match i {
                    48 | 74 => shape.map(reg, p),
                    _ => skeleton.place(reg, p),
                };
                Joint {
                    name: b.name.clone(),
                    parent: b.parent,
                    head_m: place(b.head_m),
                    tail_m: place(b.tail_m),
                }
            })
            .collect();
        // A shared station has one fitted position. Across a region boundary
        // the child's warp owns its pivot, including the end of its parent.
        // Offset branches such as the digits must keep their authored origins.
        for (i, source) in basis.joints.iter().enumerate() {
            if let Some(parent) = source.parent
                && basis.joints[parent].tail_m == source.head_m
            {
                joints[parent].tail_m = joints[i].head_m;
            }
        }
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
            "authored_sculta_sections",
            "estimated_hip_centers",
        ];
        if shape.adult > 0. {
            warnings.push("adult_section_form_not_population_calibrated");
        }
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
            adult_form: (shape.adult > 0.).then_some(r.sex),
            adult_form_weight: shape.adult,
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
            folds: shape.fold_weights(basis)?,
            bends: Default::default(),
            stance: Default::default(),
            touching: Default::default(),
            shape,
            skeleton,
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
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.basis.faces
    }
    pub fn skin(&self) -> &[Influence] {
        self.folds.as_deref().unwrap_or(&self.basis.influences)
    }
    pub fn joints(&self) -> &[Joint] {
        &self.joints
    }
    pub fn index(&self, name: &str) -> Result<usize> {
        let name = if name == "neck" { "neck01" } else { name };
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
                "eye" => Some("eye"),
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
        self
            .joints
            .iter()
            .position(|s| s.name == name)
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
