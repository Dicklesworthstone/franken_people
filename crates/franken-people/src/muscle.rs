//! Leg muscles: the line each one pulls along, the length its fibres work at, and the greatest
//! force it can hold still. Measurements come from the cited papers and are scaled to the
//! body. The lines run between sites on the bones authored here. A muscle without a
//! measurement gets no force.
mod table;
#[cfg(test)]
mod tests;

use crate::{Body, Frame, Point, Pose, Result, Side, atlas::Registration, math::*, parse};
use serde::Serialize;
use std::{
    f64::consts::{PI, TAU},
    sync::OnceLock,
};
pub use table::{MUSCLES, Measured, Muscle, NOT_DRAWN, SOURCES, Source, Step};

const X: Point = [1., 0., 0.];
const Y: Point = [0., 1., 0.];
const Z: Point = [0., 0., 1.];

/// Force of a square metre of muscle along its fibres, in pascals (`persad_2024`).
pub const TENSION_PA: f64 = 268_000.;
/// Sarcomere length at which `ward_2009` states fibre lengths.
pub const OPTIMUM_UM: f64 = 2.7;
/// Stretch of a tendon under the greatest force of its muscle (`arnold_2010`).
pub const TENDON_STRAIN: f64 = 0.033;
/// Share of the greatest force against sarcomere length in µm. The plateau and both slopes,
/// 0.42 and 0.52 per µm, are those of human fibres (`gollapudi_2009`). Force falls off faster
/// below 1.67 µm (`gordon_1966`) and is gone at 48% of the optimum (`raiteri_2023`).
pub const FORCE_LENGTH: [[f64; 2]; 5] = [
    [1.27, 0.],
    [1.67, 0.5926],
    [2.64, 1.],
    [2.81, 1.],
    [4.733, 0.],
];
/// Height times mass of the young women in `handsfield_2014`, in kg m. Their paper prints
/// neither. The men of `rothwell_2019` have 1.54 times the volume in both the knee extensors
/// and the hip extensors, and 144.4 kg m.
pub const LIVING_KG_M: f64 = 93.9;
/// The average body of `ward_2009`, whose fibre lengths belong to its leg lengths.
const SPECIMEN: &str = "45y man 168.4cm 82.7kg";
const SPECIMEN_KG_M: f64 = 1.684 * 82.7;
/// The posture in which those limbs were fixed. For muscles that cross the ankle `arnold_2010`
/// had to assume 20 degrees of plantarflexion, half of what was measured.
const FIXED_DEG: [(&str, f64); 3] = [("hip", -7.), ("hip_out", 2.), ("ankle", -20.)];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Bone {
    Pelvis,
    Thigh,
    Shank,
    Foot,
}

impl Bone {
    fn joint(self, side: Side) -> usize {
        let left = 2 * self as usize;
        match (self, side) {
            (Self::Pelvis, _) | (_, Side::Left) => left,
            _ => left + 20,
        }
    }
}

/// A joint with the bone beyond it and the names of its two directions.
struct Hinge {
    name: &'static str,
    beyond: Bone,
    /// Turning direction about the sideways axis of the bone above it.
    sign: f64,
    actions: [&'static str; 2],
}

const HINGES: [Hinge; 3] = [
    Hinge {
        name: "hip",
        beyond: Bone::Thigh,
        sign: -1.,
        actions: ["flexion", "extension"],
    },
    Hinge {
        name: "knee",
        beyond: Bone::Shank,
        sign: 1.,
        actions: ["flexion", "extension"],
    },
    Hinge {
        name: "ankle",
        beyond: Bone::Foot,
        sign: -1.,
        actions: ["dorsiflexion", "plantarflexion"],
    },
];

/// Moment arms about the sideways axis of the bone above each joint. Positive bends the hip
/// and the knee and lifts the foot. `None` where the muscle does not cross the joint.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Arms {
    pub hip: Option<f64>,
    pub knee: Option<f64>,
    pub ankle: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    Pulls,
    /// The whole muscle hangs slack.
    TooShort,
    /// The fibres are stretched beyond any overlap. Real muscle would resist this passively.
    TooLong,
}

/// The greatest force a muscle can hold in one pose, with every fibre active.
#[derive(Clone, Debug, Serialize)]
pub struct Capacity {
    pub optimal_fibre_m: f64,
    pub tendon_slack_m: f64,
    pub area_m2: f64,
    /// Source of the muscle's size. Dissected limbs are from old age.
    pub area_source: &'static str,
    pub reach: Reach,
    pub sarcomere_um: Option<f64>,
    pub tendon_strain: f64,
    /// Along the tendon.
    pub force_n: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Pull {
    pub id: &'static str,
    pub side: Side,
    pub path_m: f64,
    pub moment_arm_m: Arms,
    pub capacity: Option<Capacity>,
    /// Measurements that no source gave. They leave `capacity` empty.
    pub missing: Vec<&'static str>,
}

/// Sum over every muscle that turns the joint this way at full effort, without the opposing side.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Effort {
    pub side: Side,
    pub joint: &'static str,
    pub action: &'static str,
    pub moment_nm: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct LegReport {
    pub muscles: Vec<Pull>,
    pub greatest_moments: Vec<Effort>,
}

/// The leg muscles of one body. The first call fits a second body for scale.
pub struct LegMuscles<'b> {
    body: &'b Body,
    lines: Vec<Line>,
}

struct Line {
    muscle: &'static Muscle,
    side: Side,
    steps: Vec<Placed>,
    size: Option<Size>,
    missing: Vec<&'static str>,
}

#[derive(Clone, Copy)]
enum Placed {
    /// Rest position on the fitted bone.
    At(Bone, Point),
    Round(f64, bool),
}

struct Size {
    fibre_m: f64,
    /// Thickness of the muscle belly. Constant while the fibres change length and angle.
    depth_m: f64,
    slack_m: f64,
    area_m2: f64,
    area_source: &'static str,
}

/// A straight piece, or one that slides over the end of the thigh bone.
struct Piece {
    ends: [(Bone, Point); 2],
    /// Unit direction at each end, along the piece toward the other end.
    pull: [Point; 2],
    length_m: f64,
    round: bool,
}

impl<'b> LegMuscles<'b> {
    pub fn new(body: &'b Body) -> Result<Self> {
        let fixed = fixed_limbs(body)?;
        let mut lines = trace_lines(body);
        for (line, theirs) in lines.iter_mut().zip(specimen_lines_m()?) {
            let fixed_m = line.length_m(body, &fixed);
            line.measure(body, fixed_m, fixed_m / theirs);
        }
        Ok(Self { body, lines })
    }

    pub fn at(&self, frame: &Frame) -> Result<LegReport> {
        frame.check(self.body)?;
        let muscles: Vec<_> = self
            .lines
            .iter()
            .map(|line| {
                let pieces = line.pieces(self.body, frame);
                let path_m = pieces.iter().map(|p| p.length_m).sum();
                let [hip, knee, ankle] =
                    HINGES.each_ref().map(|h| h.arm(&pieces, frame, line.side));
                Pull {
                    id: line.muscle.id,
                    side: line.side,
                    path_m,
                    moment_arm_m: Arms { hip, knee, ankle },
                    capacity: line.size.as_ref().map(|s| s.capacity(path_m)),
                    missing: line.missing.clone(),
                }
            })
            .collect();
        let mut greatest_moments = Vec::new();
        for side in [Side::Left, Side::Right] {
            for (k, hinge) in HINGES.iter().enumerate() {
                for (action, sign) in hinge.actions.into_iter().zip([1., -1.]) {
                    let moment_nm = muscles
                        .iter()
                        .filter(|m| m.side == side)
                        .filter_map(|m| {
                            let a = m.moment_arm_m;
                            let arm = [a.hip, a.knee, a.ankle][k]?;
                            Some((sign * arm).max(0.) * m.capacity.as_ref()?.force_n)
                        })
                        .sum();
                    greatest_moments.push(Effort {
                        side,
                        joint: hinge.name,
                        action,
                        moment_nm,
                    });
                }
            }
        }
        Ok(LegReport {
            muscles,
            greatest_moments,
        })
    }
}

/// The posture of the dissected limbs.
fn fixed_limbs(body: &Body) -> Result<Frame> {
    let mut pose = Pose::default();
    for (name, angle) in FIXED_DEG {
        for side in [Side::Left, Side::Right] {
            pose.set(&format!("{}.{name}", side.name()), angle)?;
        }
    }
    body.pose(&pose)
}

/// Length of every line in the fixed limbs of the average specimen.
fn specimen_lines_m() -> Result<&'static [f64]> {
    static LENGTHS: OnceLock<Vec<f64>> = OnceLock::new();
    if let Some(lengths) = LENGTHS.get() {
        return Ok(lengths);
    }
    let body = Body::fit(&parse(SPECIMEN)?)?;
    let fixed = fixed_limbs(&body)?;
    let lengths = trace_lines(&body)
        .iter()
        .map(|line| line.length_m(&body, &fixed))
        .collect();
    Ok(LENGTHS.get_or_init(|| lengths))
}

/// Place every line on the fitted bones of both legs.
fn trace_lines(body: &Body) -> Vec<Line> {
    let fit = Registration::new(body);
    let mut lines = Vec::new();
    for side in [Side::Left, Side::Right] {
        let place = |bone: Bone, [x, y, z]: Point| {
            let p = mul([side.sign() * x, y, z], 0.001);
            fit.place(p, bone.joint(side) as u8)
        };
        // How much the fit widens the knee from front to back.
        let [front, back] = [-35., 15.].map(|y| place(Bone::Thigh, [95., y, 505.]));
        let widening = dist(front, back) / 0.050;
        for muscle in MUSCLES {
            let steps = muscle.line.iter().map(|step| match *step {
                Step::At(bone, p) => Placed::At(bone, place(bone, p)),
                Step::Round { radius_mm, behind } => {
                    Placed::Round(0.001 * radius_mm * widening, behind)
                }
            });
            lines.push(Line {
                muscle,
                side,
                steps: steps.collect(),
                size: None,
                missing: Vec::new(),
            });
        }
    }
    lines
}

impl Line {
    fn length_m(&self, body: &Body, frame: &Frame) -> f64 {
        self.pieces(body, frame).iter().map(|p| p.length_m).sum()
    }

    fn pieces(&self, body: &Body, frame: &Frame) -> Vec<Piece> {
        let thigh = Bone::Thigh.joint(self.side);
        let knee = frame.heads[Bone::Shank.joint(self.side)];
        let axes = [X, Y, Z].map(|v| rot(frame.world[thigh], v));
        let mut pieces = Vec::new();
        let mut last = None;
        let mut over = None;
        for step in &self.steps {
            match *step {
                Placed::Round(radius, behind) => over = Some((radius, behind)),
                Placed::At(bone, rest) => {
                    let to = (bone, frame.transform(body, bone.joint(self.side), rest));
                    if let Some(from) = last.replace(to) {
                        let (length_m, pull) = match over {
                            Some((r, behind)) => around(from.1, to.1, knee, axes, r, behind),
                            None => straight(from.1, to.1),
                        };
                        pieces.push(Piece {
                            ends: [from, to],
                            pull,
                            length_m,
                            round: over.take().is_some(),
                        });
                    }
                }
            }
        }
        pieces
    }

    /// Scale the measurements to this body. Fibre and tendon lengths follow the length of the
    /// line, because muscle length keeps its proportion to the bones (`handsfield_2014`). Volume
    /// follows height times mass (the same source, R² 0.92 for the whole leg).
    fn measure(&mut self, body: &Body, fixed_m: f64, scale: f64) {
        let m = self.muscle;
        self.missing = [
            ("fibre length", m.fibre_cm.is_none()),
            ("sarcomere length", m.sarcomere_um.is_none()),
            ("fibre angle", m.pennation_deg.is_none()),
            (
                "muscle size",
                m.area_cm2.is_none() && m.volume_cm3.is_none(),
            ),
        ]
        .into_iter()
        .filter_map(|(name, missing)| missing.then_some(name))
        .collect();
        let (Some(fibre), Some(sarcomere), Some(pennation)) =
            (m.fibre_cm, m.sarcomere_um, m.pennation_deg)
        else {
            return;
        };
        let fibre_m = 0.01 * fibre.mean * scale;
        let (sin, cos) = pennation.mean.to_radians().sin_cos();
        let depth_m = fibre_m * sin;
        let person = body.person();
        let bulk = person.request.mass_kg * person.height_m;
        let (area_m2, area_source) = match (m.volume_cm3, m.area_cm2) {
            (Some(v), _) => (
                1e-6 * v.mean * (bulk / LIVING_KG_M) * cos / fibre_m,
                v.source,
            ),
            (None, Some(a)) => (1e-4 * a.mean * (bulk / SPECIMEN_KG_M) / scale, a.source),
            (None, None) => return,
        };
        // The tendon takes up what the fibres left of the line in the fixed limb.
        let fixed_fibre = fibre_m * sarcomere.mean / OPTIMUM_UM;
        let slack_m = fixed_m - (fixed_fibre * fixed_fibre - depth_m * depth_m).sqrt();
        if slack_m > 0. {
            self.size = Some(Size {
                fibre_m,
                depth_m,
                slack_m,
                area_m2,
                area_source,
            });
        } else {
            self.missing.push("tendon length");
        }
    }
}

impl Hinge {
    /// Everything beyond the joint feels the pull of the piece that crosses it.
    fn arm(&self, pieces: &[Piece], frame: &Frame, side: Side) -> Option<f64> {
        let centre = frame.heads[self.beyond.joint(side)];
        let above = match self.beyond {
            Bone::Foot => Bone::Shank,
            Bone::Shank => Bone::Thigh,
            _ => Bone::Pelvis,
        };
        let axis = mul(rot(frame.world[above.joint(side)], X), self.sign);
        pieces
            .iter()
            .filter(|p| p.ends[0].0 < self.beyond && self.beyond <= p.ends[1].0)
            .map(|p| {
                // The round end belongs to the thigh, so at the hip the near end counts.
                let (at, force) = if p.round && self.beyond == Bone::Thigh {
                    (p.ends[0].1, mul(p.pull[0], -1.))
                } else {
                    (p.ends[1].1, p.pull[1])
                };
                dot(axis, cross(sub(at, centre), force))
            })
            .reduce(|a, b| a + b)
    }
}

impl Size {
    /// Hold the muscle and its tendon in balance. The tendon stretches until both pull alike.
    fn capacity(&self, path_m: f64) -> Capacity {
        let cos_optimum = (1. - (self.depth_m / self.fibre_m).powi(2)).sqrt();
        let state = |tendon: f64| {
            let along = (path_m - tendon).max(0.);
            let fibre = along.hypot(self.depth_m);
            let um = OPTIMUM_UM * fibre / self.fibre_m;
            (um, force_share(um) * along / fibre / cos_optimum)
        };
        let strain = |tendon: f64| tendon / self.slack_m - 1.;
        let (mut low, mut high) = (self.slack_m, self.slack_m * (1. + 2. * TENDON_STRAIN));
        for _ in 0..50 {
            let middle = 0.5 * (low + high);
            if state(middle).1 > tendon_share(strain(middle)) {
                low = middle;
            } else {
                high = middle;
            }
        }
        let (um, share) = state(low);
        let reach = if path_m <= self.slack_m {
            Reach::TooShort
        } else if share > 0. {
            Reach::Pulls
        } else if um > OPTIMUM_UM {
            Reach::TooLong
        } else {
            Reach::TooShort
        };
        let pulls = reach == Reach::Pulls;
        Capacity {
            optimal_fibre_m: self.fibre_m,
            tendon_slack_m: self.slack_m,
            area_m2: self.area_m2,
            area_source: self.area_source,
            reach,
            sarcomere_um: (reach != Reach::TooShort).then_some(um),
            tendon_strain: if pulls { strain(low) } else { 0. },
            force_n: if pulls {
                TENSION_PA * self.area_m2 * share
            } else {
                0.
            },
        }
    }
}

fn force_share(um: f64) -> f64 {
    FORCE_LENGTH
        .windows(2)
        .find(|w| (w[0][0]..=w[1][0]).contains(&um))
        .map_or(0., |w| {
            w[0][1] + (w[1][1] - w[0][1]) * (um - w[0][0]) / (w[1][0] - w[0][0])
        })
}

/// Tendon force as a share of the muscle's greatest force. A soft start up to half the stretch,
/// then a straight line. Only the stretch at full force is measured. The shape is an assumption.
fn tendon_share(strain: f64) -> f64 {
    let x = (strain / TENDON_STRAIN).max(0.);
    if x < 0.5 {
        4. / 3. * x * x
    } else {
        4. / 3. * x - 1. / 3.
    }
}

fn straight(a: Point, b: Point) -> (f64, [Point; 2]) {
    let toward = unit(sub(b, a));
    (dist(a, b), [toward, mul(toward, -1.)])
}

/// Shortest way from `a` down to `b` past a cylinder about `centre`, with the directions of the
/// two ends. `axes` are the sideways, backward and upward directions of the thigh.
fn around(
    a: Point,
    b: Point,
    centre: Point,
    [across, back, up]: [Point; 3],
    radius: f64,
    behind: bool,
) -> (f64, [Point; 2]) {
    let out = if behind { back } else { mul(back, -1.) };
    let flat = |p| {
        let d = sub(p, centre);
        [dot(d, out), dot(d, up)]
    };
    let ends = [flat(a), flat(b)];
    let away = ends.map(|[x, y]| x.hypot(y));
    // A site on the bone can lie just inside the round end after fitting.
    let r = radius.min(0.97 * away[0].min(away[1]));
    // Where the two tangents touch, as angles from `out` toward `up`.
    let turn = [0, 1].map(|i| (r / away[i]).acos());
    let angle = ends.map(|[x, y]| y.atan2(x));
    let touch = [angle[0] - turn[0], angle[1] + turn[1]];
    let arc = (touch[0] - touch[1]).rem_euclid(TAU);
    // Past half a turn the tendon has lifted off and runs straight.
    if arc > 1.15 * PI {
        return straight(a, b);
    }
    let tangent = away.map(|d| (d * d - r * r).sqrt());
    let run = tangent[0] + r * arc + tangent[1];
    let shift = dot(sub(b, a), across);
    let length = run.hypot(shift);
    let pull = [0, 1].map(|i| {
        let (sin, cos) = touch[i].sin_cos();
        let v = [r * cos - ends[i][0], r * sin - ends[i][1]].map(|x| x / tangent[i]);
        let side = if i == 0 { shift } else { -shift };
        add(
            mul(add(mul(out, v[0]), mul(up, v[1])), run / length),
            mul(across, side / length),
        )
    });
    (length, pull)
}
