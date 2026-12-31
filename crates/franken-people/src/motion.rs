//! Deterministic, bounded clips with a continuous time API and explicit endpoints.
use crate::{
    Alive, Body, Error, Frame, Goal, Look, Point, Pose, Result, Side, Support, bounded,
    math::{Q, dist, mix, turn},
    reach::validate_goals,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
mod face;
pub(crate) use face::blink;

pub const CLIPS: &[&str] = &[
    "squat", "walk", "reach", "wave", "plie", "prep", "piano", "violin", "drive", "face", "stand",
    "wait",
];
pub const MAX_SAMPLES: usize = 1801;
pub const MAX_KEYS: usize = 256;
/// Longest note of a clip in bytes.
pub const MAX_NOTE_BYTES: usize = 2000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub time_s: f64,
    pub pose: Pose,
}

/// Keep hands on fixed points while the rest of the body follows its keys.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hold {
    pub goals: Vec<Goal>,
    #[serde(default)]
    pub from_s: f64,
    /// The end of the clip when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_s: Option<f64>,
    /// Time to ease onto the target before the hold and away from it afterwards.
    #[serde(default)]
    pub blend_s: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    /// Start and stop at every key.
    #[default]
    Smooth,
    /// Constant rate between keys. Use it with dense keys.
    Linear,
}
impl Easing {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub keys: Vec<Key>,
    #[serde(default, skip_serializing_if = "Easing::is_default")]
    pub easing: Easing,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holds: Vec<Hold>,
    /// Lean from the ankles and hips to keep the weight over both planted feet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub balance: bool,
    /// Sway, breathe and move the weight on top of the keys, over planted feet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alive: Option<Alive>,
    /// Let the eyes wander and blink on top of the keys. Any motion can have it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
    /// Where the clip comes from and what it does not claim. Exports carry it along.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Checked by the reader or set by a generator. A standalone JSON clip
    /// carries no fit or timing claims, only its keys, controls and note.
    #[serde(skip)]
    pub source: crate::MotionSource,
}

/// A trace is deliberately small enough to keep velocities and contact statistics together.
/// Generate the vertex buffer on demand. Timestamps are distinct after glTF f32 conversion.
#[derive(Debug, Clone)]
pub struct Sample {
    pub time_s: f64,
    pub frame: Frame,
}

#[derive(Debug, Clone, Serialize)]
pub struct MotionReport {
    pub kind: &'static str,
    pub samples: usize,
    pub duration_s: f64,
    pub peak_left_foot_drift_m: f64,
    pub peak_right_foot_drift_m: f64,
    /// Maximum ankle or toe-base displacement from the first exported sample.
    pub peak_left_foot_travel_from_start_m: f64,
    pub peak_right_foot_travel_from_start_m: f64,
    /// Fastest horizontal motion of sole skin that stays on the ground for 50 ms.
    pub peak_contact_slip_m_s: f64,
    /// Largest distance between a held hand and its target. Absent without holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peak_hold_error_mm: Option<f64>,
    /// Least distance from the resting centre of mass to the nearer end of the feet, for a
    /// clip that asks for balance. Negative where the joints ran out before it got there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub least_balance_margin_mm: Option<f64>,
    pub peak_channel_rate_deg_s: BTreeMap<String, f64>,
    pub root_at_midpoint_m: Point,
    pub max_step_s: f64,
}

fn eased(x: f64) -> f64 {
    (x * x * x * (10. + x * (-15. + 6. * x))).clamp(0., 1.)
}

fn pose_between(a: &Pose, b: &Pose, t: f64) -> Pose {
    let mut angles = BTreeMap::new();
    for k in a.angles_deg.keys().chain(b.angles_deg.keys()) {
        let u = a.effective_angle(k);
        let v = b.effective_angle(k);
        angles.insert(k.clone(), u + (v - u) * t);
    }
    Pose {
        angles_deg: angles,
        support: a.support,
        translation_m: mix(a.translation_m, b.translation_m, t),
        rotation_xyzw: turn_between(a.rotation_xyzw, b.rotation_xyzw, t),
        expression: blend(&a.expression, &b.expression, t),
        breath_l: a.breath_l + (b.breath_l - a.breath_l) * t,
    }
}

/// A facial action that one of the poses leaves out has no strength there.
fn blend(a: &BTreeMap<String, f64>, b: &BTreeMap<String, f64>, t: f64) -> BTreeMap<String, f64> {
    let of = |m: &BTreeMap<String, f64>, k: &str| m.get(k).copied().unwrap_or(0.);
    let mix = |k: &String| (k.clone(), of(a, k) * (1. - t) + of(b, k) * t);
    a.keys().chain(b.keys()).map(mix).collect()
}

/// The shorter way round between two turns of the whole body, at a constant rate.
fn turn_between(a: Option<[f64; 4]>, b: Option<[f64; 4]>, t: f64) -> Option<[f64; 4]> {
    if a.is_none() && b.is_none() {
        return None;
    }
    let of = |q: Option<[f64; 4]>| q.map_or_else(Q::identity, turn);
    let mut q = of(a);
    Some(q.slerp(&of(b), t).to_array())
}

/// Skin inside this band above the ground counts as touching it.
const TOUCH_M: f64 = 0.0015;

/// Material points on the soles, thinned to a few hundred.
struct Soles(Vec<usize>);

impl Soles {
    fn new(b: &Body) -> Self {
        let all: Vec<usize> = (0..b.vertices.len())
            .filter(|&i| b.vertices[i][2] < 0.004)
            .collect();
        let stride = (all.len() / 240).max(1);
        Self(all.into_iter().step_by(stride).collect())
    }
    fn at(&self, b: &Body, f: &Frame) -> Vec<Point> {
        self.0.iter().map(|&i| b.skin_point(f, i)).collect()
    }
}

/// Contact shorter than this is a foot landing or leaving, not one that carries weight.
const DWELL_S: f64 = 0.05;

/// Fastest horizontal motion of sole skin that rests on the ground for a while. A foot
/// that rolls has no such speed at its contact. A foot that slides carries all of it.
fn contact_slip(samples: &[Sample], soles: &[Vec<Point>]) -> f64 {
    let mut slip = 0_f64;
    for (i, here) in soles.iter().enumerate() {
        let Some(next) = soles.get(i + 1) else {
            continue;
        };
        let start = samples[i].time_s;
        let dt = samples[i + 1].time_s - start;
        let until = samples
            .partition_point(|s| s.time_s < start + DWELL_S - 1e-9)
            .max(i + 1)
            + 1;
        for (k, (p, q)) in here.iter().zip(next).enumerate() {
            if soles[i..until.min(soles.len())]
                .iter()
                .all(|f| f[k][2] <= TOUCH_M)
            {
                slip = slip.max((p[0] - q[0]).hypot(p[1] - q[1]) / dt);
            }
        }
    }
    slip
}

fn edits(mut pose: Pose, changes: &[&str]) -> Result<Pose> {
    for item in changes {
        pose.edit(item)?;
    }
    pose.validate()?;
    Ok(pose)
}

impl Clip {
    /// Length of a named motion when nobody asks for another, in seconds.
    pub fn usual_s(name: &str) -> f64 {
        match name {
            "face" => face::LENGTH_S,
            "stand" | "wait" => 30.,
            _ => 2.5,
        }
    }

    /// Any motion from `CLIPS`. A walk depends on the body and on its speed, and it comes
    /// with one key per frame. The other motions ignore both.
    pub fn named(
        body: &Body,
        name: &str,
        duration_s: f64,
        fps: u32,
        speed_m_s: Option<f64>,
    ) -> Result<(Self, Option<crate::Gait>)> {
        if name == "walk" {
            let (clip, gait) = Self::walk(body, speed_m_s, duration_s, fps)?;
            return Ok((clip, Some(gait)));
        }
        if speed_m_s.is_some() {
            return Err(Error::new(
                "usage",
                format!("{name} has no walking speed"),
                "Use the speed with the walk motion.",
            ));
        }
        let mut clip = Self::preset(name, duration_s)?;
        clip.source.for_fit(body, fps);
        Ok((clip, None))
    }

    /// A motion that is the same for every body. Use `named` for a walk.
    pub fn preset(name: &str, duration_s: f64) -> Result<Self> {
        if name == "face" {
            // It keeps its own times, because a slow blink is not a blink.
            bounded("duration_s", duration_s, face::LENGTH_S, 120.)?;
            let result = Self {
                keys: face::keys(duration_s)?,
                easing: Easing::Linear,
                note: Some(face::NOTE.into()),
                ..Self::default()
            };
            result.validate()?;
            return result.generated(name, None);
        }
        bounded("duration_s", duration_s, 0.1, 120.)?;
        let stand = Pose::preset("stand")?;
        let mut keys = Vec::new();
        let mut add = |fraction: f64, pose: Pose| {
            keys.push(Key {
                time_s: fraction * duration_s,
                pose,
            })
        };
        match name {
            "squat" | "reach" => {
                add(0., stand.clone());
                add(0.5, Pose::preset(name)?);
                add(1., stand);
            }
            "wave" => {
                let up = edits(
                    stand.clone(),
                    &[
                        "right.shoulder=35",
                        "right.abduct=53",
                        "right.elbow=113",
                        "right.arm_twist=67",
                        "right.pronate=24",
                        "gaze=-10",
                    ],
                )?;
                add(0., stand.clone());
                for (t, w) in [
                    (0.30, "right.deviation=-20"),
                    (0.43, "right.deviation=13"),
                    (0.56, "right.deviation=-20"),
                    (0.69, "right.deviation=13"),
                ] {
                    add(t, edits(up.clone(), &[w])?);
                }
                add(1., stand);
            }
            "plie" => {
                let up = edits(
                    Pose {
                        support: Support::Turnout,
                        ..stand
                    },
                    &["turnout=45", "abduct=40", "elbow=20"],
                )?;
                add(0., up.clone());
                add(0.5, Pose::preset("plie")?);
                add(1., up);
            }
            "prep" => {
                let reach = Pose::preset("prep")?;
                let grip = edits(
                    reach.clone(),
                    &[
                        "right.index=48",
                        "right.middle=58",
                        "right.ring=60",
                        "right.little=65",
                        "right.thumb=38",
                        "right.thumb_lift=30",
                        "right.thumb_across=24",
                    ],
                )?;
                add(0., stand.clone());
                add(0.25, reach);
                add(0.33, grip.clone());
                add(
                    0.52,
                    edits(
                        grip.clone(),
                        &["right.shoulder=59", "right.elbow=49", "twist=12", "gaze=20"],
                    )?,
                );
                add(
                    0.7,
                    edits(
                        grip,
                        &[
                            "right.shoulder=47",
                            "right.elbow=30",
                            "twist=26",
                            "gaze=18",
                            "right.pronate=72",
                        ],
                    )?,
                );
                add(0.8, edits(Pose::preset("prep")?, &["twist=26"])?);
                add(1., stand);
            }
            "stand" | "wait" => {
                let mut easy = stand;
                for side in ["left", "right"] {
                    easy.rest_hand(side, 0.)?;
                }
                add(0., easy.clone());
                add(1., easy);
            }
            "piano" => {
                let ready = Pose::preset("piano")?;
                add(0., ready.clone());
                for (i, f) in [
                    "thumb", "index", "middle", "ring", "little", "ring", "middle", "index",
                ]
                .iter()
                .enumerate()
                {
                    let mut p = ready.clone();
                    p.set(&format!("right.{f}"), 36.)?;
                    p.set("left.middle", if i % 4 == 0 { 35. } else { 20. })?;
                    add((i as f64 + 1.) / 9., p);
                }
                add(1., ready);
            }
            "violin" => {
                let ready = Pose::preset("violin")?;
                add(0., ready.clone());
                add(
                    0.33,
                    edits(
                        ready.clone(),
                        &["right.elbow=50", "right.abduct=62", "left.middle=58"],
                    )?,
                );
                add(
                    0.66,
                    edits(
                        ready.clone(),
                        &["right.elbow=110", "right.abduct=34", "left.index=36"],
                    )?,
                );
                add(1., ready);
            }
            "drive" => {
                let ready = Pose::preset("drive")?;
                add(0., ready.clone());
                add(
                    0.38,
                    edits(
                        ready.clone(),
                        &[
                            "left.shoulder=53",
                            "right.shoulder=25",
                            "left.elbow=42",
                            "right.elbow=67",
                            "gaze=38",
                        ],
                    )?,
                );
                add(0.72, edits(ready.clone(), &["gaze=-55", "twist=-20"])?);
                add(1., ready);
            }
            "walk" => {
                return Err(Error::new(
                    "usage",
                    "A walk depends on the body that performs it",
                    "Use Clip::named or Clip::walk with a fitted body.",
                ));
            }
            _ => {
                return Err(Error::new(
                    "unknown_motion",
                    format!("Unknown motion {name:?}"),
                    "Use people presets --json or pass --clip with custom keyframes.",
                ));
            }
        }
        let result = Self {
            keys,
            balance: name == "squat",
            alive: match name {
                "stand" => Some(Alive::new(1, false)),
                "wait" => Some(Alive::new(1, true)),
                _ => None,
            },
            // Nobody stares without a blink, whatever they do. The chin holds a violin, so a
            // violinist's eyes wander too little for the head to follow.
            look: Some(match name {
                "violin" => Look {
                    wander: 0.3,
                    ..Look::new(1)
                },
                _ => Look::new(1),
            }),
            note: Some(match name {
                "stand" | "wait" => format!("{} {}", crate::stand::NOTE, crate::look::NOTE),
                _ => crate::look::NOTE.into(),
            }),
            ..Self::default()
        };
        result.validate()?;
        result.generated(name, None)
    }

    pub fn validate(&self) -> Result<()> {
        if !(2..=MAX_KEYS).contains(&self.keys.len()) {
            return Err(Error::new(
                "invalid_clip",
                "A clip requires 2 to 256 keys",
                "Provide a start and end pose.",
            ));
        }
        if self.keys[0].time_s != 0. {
            return Err(Error::new(
                "invalid_clip",
                "First key must be at time zero",
                "Set keys[0].time_s to 0.",
            ));
        }
        for (i, k) in self.keys.iter().enumerate() {
            bounded("time_s", k.time_s, 0., 120.)?;
            k.pose.validate().map_err(|mut e| {
                e.message = format!("Key {i} at {} s. {}", k.time_s, e.message);
                e
            })?;
            if i > 0 {
                let prev = &self.keys[i - 1];
                if k.time_s - prev.time_s < 0.001 {
                    return Err(Error::new(
                        "invalid_clip",
                        "Clip times must be strictly increasing",
                        "Allow at least 1 ms between keys.",
                    ));
                }
                if k.pose.support == Support::Turnout
                    && (k.pose.angle("left.turnout") != prev.pose.angle("left.turnout")
                        || k.pose.translation_m != prev.pose.translation_m)
                {
                    return Err(Error::new(
                        "invalid_clip",
                        "A planted turnout cannot translate or change foot angles",
                        "Keep the same turnout and translation on all keys.",
                    ));
                }
                if self.easing == Easing::Linear && k.pose.support == Support::Turnout {
                    return Err(Error::new(
                        "invalid_clip",
                        "A planted turnout needs smooth easing",
                        "Remove easing or choose another support mode.",
                    ));
                }
                if k.pose.support != prev.pose.support {
                    return Err(Error::new(
                        "invalid_clip",
                        "A change of support needs a separately solved transition",
                        "Use one support mode throughout this clip.",
                    ));
                }
            }
        }
        if self.note.as_ref().is_some_and(|n| n.len() > MAX_NOTE_BYTES) {
            return Err(Error::new(
                "invalid_clip",
                format!("The note exceeds {MAX_NOTE_BYTES} UTF-8 bytes"),
                "Shorten the note.",
            ));
        }
        if self.balance && self.keys[0].pose.support != Support::Both {
            return Err(Error::new(
                "invalid_clip",
                "Balance needs both feet planted",
                "Use the both support mode on every key, or remove balance.",
            ));
        }
        if let Some(look) = &self.look {
            look.validate()?;
        }
        if let Some(alive) = &self.alive {
            alive.validate(self.duration())?;
            if self.keys[0].pose.support != Support::Both {
                return Err(Error::new(
                    "invalid_clip",
                    "A living stand needs both feet planted",
                    "Use the both support mode on every key, or remove alive.",
                ));
            }
        }
        self.validate_holds()
    }

    fn duration(&self) -> f64 {
        self.keys.last().map_or(0., |k| k.time_s)
    }

    fn validate_holds(&self) -> Result<()> {
        let end = self.duration();
        let mut busy: Vec<(Side, [f64; 2], [f64; 2])> = Vec::new();
        for h in &self.holds {
            validate_goals(&h.goals)?;
            bounded("blend_s", h.blend_s, 0., 120.)?;
            bounded("from_s", h.from_s, 0., end)?;
            let to = h.to_s.unwrap_or(end);
            bounded("to_s", to, h.from_s, end)?;
            let held = [h.from_s, to];
            let window = [h.from_s - h.blend_s, to + h.blend_s];
            for g in &h.goals {
                // Blends may meet, because both have let go there. The holds may not.
                if busy.iter().any(|&(side, other, wide)| {
                    side == g.side
                        && (window[0] < wide[1] && wide[0] < window[1]
                            || held[0] <= other[1] && other[0] <= held[1])
                }) {
                    return Err(Error::new(
                        "invalid_clip",
                        format!("Two holds claim the {} hand at once", g.side.name()),
                        "Separate the holds, including their blend time.",
                    ));
                }
                busy.push((g.side, held, window));
            }
        }
        Ok(())
    }

    /// Evaluate one time on a body, including balance and held hands.
    pub fn pose_at(&self, body: &Body, time_s: f64) -> Result<Pose> {
        self.validate()?;
        bounded("time_s", time_s, 0., self.duration())?;
        self.resolve(body, time_s)
    }

    /// Each time is solved from its own key pose. The result never depends on the
    /// sampling rate or on earlier frames.
    pub(crate) fn resolve(&self, body: &Body, t: f64) -> Result<Pose> {
        let mut pose = self.interpolate(t);
        body.check_elbows(&pose)?;
        if self.balance {
            pose = body.poised(&pose)?;
        }
        let mut still = None;
        if let Some(alive) = &self.alive {
            let swaying = body.alive(&pose, alive, t, self.duration())?;
            still = Some(std::mem::replace(&mut pose, swaying));
        }
        for h in &self.holds {
            let to = h.to_s.unwrap_or_else(|| self.duration());
            let outside = (h.from_s - t).max(t - to).max(0.);
            let weight = if outside == 0. {
                1.
            } else if outside < h.blend_s {
                eased(1. - outside / h.blend_s)
            } else {
                continue;
            };
            // While easing in or out the body may still be too far away. Head for the
            // closest point then, and insist on the target only during the hold itself.
            let (solved, _) = if weight < 1. {
                body.reach(&pose, &h.goals, false)?
            } else {
                body.reach_exact(&pose, &h.goals, false).map_err(|mut e| {
                    e.message = format!("At {t:.3} s. {}", e.message);
                    if e.code == "unreachable" {
                        e.hint =
                            "Move the target, shorten the hold or bring the keyed pose closer."
                                .into();
                    }
                    e
                })?
            };
            for (key, &value) in &solved.angles_deg {
                let start = pose.angle(key);
                if value != start {
                    pose.angles_deg
                        .insert(key.clone(), start + (value - start) * weight);
                }
            }
        }
        // Last, because everything before it can move the head.
        if let Some(look) = &self.look {
            let still = still.as_ref().unwrap_or(&pose);
            pose = body.look(&pose, still, look, t, self.duration())?;
        }
        body.check_elbows(&pose)?;
        Ok(pose)
    }

    fn interpolate(&self, t: f64) -> Pose {
        let i = self.keys.partition_point(|k| k.time_s < t);
        if i == 0 || self.keys[i].time_s == t {
            return self.keys[i].pose.clone();
        }
        let (a, b) = (&self.keys[i - 1], &self.keys[i]);
        let u = (t - a.time_s) / (b.time_s - a.time_s);
        pose_between(
            &a.pose,
            &b.pose,
            match self.easing {
                Easing::Smooth => eased(u),
                Easing::Linear => u,
            },
        )
    }

    /// Interpolate the keys alone. Use `pose_at` to include balance and held hands.
    pub fn at(&self, time_s: f64) -> Result<Pose> {
        self.validate()?;
        bounded("time_s", time_s, 0., self.keys[self.keys.len() - 1].time_s)?;
        let p = self.interpolate(time_s);
        p.validate()?;
        Ok(p)
    }

    pub fn sample(&self, b: &Body, fps: u32) -> Result<(Vec<Sample>, MotionReport)> {
        self.sample_with(b, fps, || Ok(()))
    }

    pub fn sample_with(
        &self,
        b: &Body,
        fps: u32,
        mut checkpoint: impl FnMut() -> Result<()>,
    ) -> Result<(Vec<Sample>, MotionReport)> {
        self.validate()?;
        bounded("fps", fps as f64, 1., 240.)?;
        let duration = self.keys[self.keys.len() - 1].time_s;
        let intervals = |d: f64| {
            let k = d * f64::from(fps);
            // A decimal duration may straddle an integer after subtraction.
            (k - 1e-10).ceil().max(1.) as usize
        };
        let n = self
            .keys
            .windows(2)
            .map(|k| intervals(k[1].time_s - k[0].time_s))
            .sum::<usize>();
        if n >= MAX_SAMPLES {
            return Err(Error::new(
                "too_many_frames",
                "The clip exceeds 1801 samples",
                "Lower fps, divide the clip or reduce duration.",
            ));
        }
        let mut rates = BTreeMap::<String, f64>::new();
        let mut times = Vec::with_capacity(n + 1);
        times.push(0.);
        let mut max_step_s = 0_f64;
        for keys in self.keys.windows(2) {
            let (a, b) = (&keys[0], &keys[1]);
            let count = intervals(b.time_s - a.time_s);
            let dt = (b.time_s - a.time_s) / count as f64;
            times.extend((1..count).map(|i| a.time_s + dt * (i as f64)));
            times.push(b.time_s);
            max_step_s = max_step_s.max(dt);
            let peak = match self.easing {
                Easing::Smooth => 1.875,
                Easing::Linear => 1.,
            };
            let rate = peak / (b.time_s - a.time_s);
            for key in a.pose.angles_deg.keys().chain(b.pose.angles_deg.keys()) {
                let v = rate * (a.pose.effective_angle(key) - b.pose.effective_angle(key)).abs();
                let entry = rates.entry(key.clone()).or_default();
                *entry = entry.max(v);
            }
        }
        let mut samples: Vec<Sample> = Vec::with_capacity(n + 1);
        let mut travel = [0_f64; 2];
        let mut peak = [0_f64; 2];
        let soles = Soles::new(b);
        let mut touch = Vec::with_capacity(n + 1);
        let mut hold_error = None;
        let mut margin: Option<f64> = None;
        let mut last: Option<Pose> = None;
        let solved =
            self.balance || self.alive.is_some() || self.look.is_some() || !self.holds.is_empty();
        for (index, time_s) in times.into_iter().enumerate() {
            checkpoint()?;
            let pose = self.resolve(b, time_s)?;
            let frame = b.pose(&pose).map_err(|mut e| {
                e.message = format!("Frame {index} at {time_s} s. {}", e.message);
                e
            })?;
            let drift = frame.contact_drift_m(b)?;
            for side in 0..2 {
                peak[side] = peak[side].max(drift[side]);
                if let Some(first) = samples.first() {
                    for j in crate::rig::FOOT_STATIONS[side] {
                        travel[side] =
                            travel[side].max(dist(first.frame.heads()[j], frame.heads()[j]));
                    }
                }
            }
            touch.push(soles.at(b, &frame));
            if let Some(before) = samples.last() {
                let dt = time_s - before.time_s;
                if let Some(old) = last.filter(|_| solved) {
                    // A solved pose has no closed-form rate, so measure its angles.
                    for (key, &value) in &pose.angles_deg {
                        let rate = (value - old.angle(key)).abs() / dt;
                        let entry = rates.entry(key.clone()).or_default();
                        *entry = entry.max(rate);
                    }
                }
            }
            for h in &self.holds {
                if time_s >= h.from_s && time_s <= h.to_s.unwrap_or(duration) {
                    for g in &h.goals {
                        let miss = dist(b.hand_m(&frame, g.side, g.site)?, g.target_m) * 1000.;
                        hold_error = Some(hold_error.unwrap_or(0_f64).max(miss));
                    }
                }
            }
            if self.balance {
                let here = b.poise_margin_m(&pose)? * 1000.;
                margin = Some(margin.map_or(here, |m| m.min(here)));
            }
            last = Some(pose);
            samples.push(Sample { time_s, frame });
        }
        let mid = 0.5 * duration;
        let root = b
            .pose(&self.resolve(b, mid)?)
            .map_err(|mut e| {
                e.message = format!("Midpoint at {mid} s. {}", e.message);
                e
            })?
            .heads()[0];
        let report = MotionReport {
            kind: "authored_kinematic",
            samples: samples.len(),
            duration_s: duration,
            peak_left_foot_drift_m: peak[0],
            peak_right_foot_drift_m: peak[1],
            peak_left_foot_travel_from_start_m: travel[0],
            peak_right_foot_travel_from_start_m: travel[1],
            peak_contact_slip_m_s: contact_slip(&samples, &touch),
            peak_hold_error_mm: hold_error,
            least_balance_margin_mm: margin,
            peak_channel_rate_deg_s: rates,
            root_at_midpoint_m: root,
            max_step_s,
        };
        let playback = self.playback(b, fps, samples.len(), duration, "keys_and_substeps")?;
        crate::playback::bind(&mut samples, playback, self.note.clone());
        Ok((samples, report))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, parse};
    /// An action that only one key names grows from nothing, without a jump at either key.
    #[test]
    fn expressions_blend_between_keys() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let mut smile = Pose::default();
        smile.express("corner_pull=0.8").unwrap();
        let mut blink = smile.clone();
        blink.express("lid_close=1").unwrap();
        let keys = [Pose::default(), smile, blink, Pose::default()];
        let clip = Clip {
            easing: Easing::Smooth,
            holds: vec![],
            balance: false,
            alive: None,
            look: None,
            note: None,
            source: Default::default(),
            keys: (0..)
                .map(f64::from)
                .zip(keys)
                .map(|(time_s, pose)| Key { time_s, pose })
                .collect(),
        };
        let at = |t: f64, name: &str| {
            clip.at(t)
                .unwrap()
                .expression
                .get(name)
                .copied()
                .unwrap_or(0.)
        };
        assert_eq!(
            [at(0., "left.corner_pull"), at(1., "left.corner_pull")],
            [0., 0.8]
        );
        assert!((at(0.5, "left.corner_pull") - 0.4).abs() < 1e-12);
        assert_eq!(
            [at(0.5, "left.lid_close"), at(1.5, "left.lid_close")],
            [0., 0.5]
        );
        assert!((at(1.5, "right.corner_pull") - 0.8).abs() < 1e-12);
        let (samples, _) = clip.sample(&body, 60).unwrap();
        for pair in samples.windows(2) {
            let steps = pair[0].frame.strengths.iter().zip(&pair[1].frame.strengths);
            // The steepest part of the easing goes 1.875 times as fast as its mean.
            assert!(steps.map(|(a, b)| (a - b).abs()).fold(0., f64::max) < 1.9 / 60.);
        }
    }

    #[test]
    fn sparse_phalanx_overrides_interpolate_from_inherited_angles() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let mut a = Pose::default();
        a.edit("index=60").unwrap();
        let mut b = a.clone();
        b.edit("index.mcp=48").unwrap();
        b.edit("index.pip=60").unwrap();
        b.edit("index.dip=39").unwrap();
        let mut clip = Clip {
            easing: Easing::Smooth,
            holds: vec![],
            balance: false,
            alive: None,
            look: None,
            note: None,
            source: Default::default(),
            keys: vec![
                Key {
                    time_s: 0.,
                    pose: a.clone(),
                },
                Key {
                    time_s: 1.,
                    pose: b,
                },
                Key {
                    time_s: 2.,
                    pose: a,
                },
            ],
        };
        let (samples, report) = clip.sample(&body, 20).unwrap();
        assert!(report.peak_channel_rate_deg_s.values().all(|&v| v == 0.));
        for sample in &samples {
            assert_eq!(sample.frame.heads(), samples[0].frame.heads());
        }
        clip.keys[1].pose.edit("left.index.pip=80").unwrap();
        for t in [0.5, 1.5] {
            assert_eq!(clip.at(t).unwrap().angle("left.index.pip"), 70.);
        }
        assert_eq!(
            clip.sample(&body, 20).unwrap().1.peak_channel_rate_deg_s["left.index.pip"],
            37.5
        );
    }
    #[test]
    fn bounded_time_and_feet() {
        for desc in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let c = Clip::preset("squat", 2.5).unwrap();
            let (s, r) = c.sample(&b, 24).unwrap();
            assert_eq!(s.len(), 61);
            assert_eq!(s[0].frame.heads(), s[60].frame.heads());
            assert!(r.peak_right_foot_drift_m < 0.002 && r.peak_left_foot_drift_m < 0.002);
            let bottom = Pose::preset("squat").unwrap().angle("left.knee");
            assert!(bottom > 90.);
            assert_eq!(c.at(1.25).unwrap().angle("left.knee"), bottom);
            let mut irregular = c.clone();
            irregular.keys[1].time_s = 0.375;
            irregular.keys[2].time_s = 1.125;
            let (samples, report) = irregular.sample(&b, 20).unwrap();
            assert_eq!(samples.len(), 24);
            assert_eq!(samples[8].time_s, 0.375);
            assert_eq!(samples[8].frame.heads(), s[30].frame.heads());
            assert!(report.max_step_s <= 0.05);
            assert!(c.at(f64::NAN).is_err());
            assert!(c.at(2.51).is_err());
            let mut wrong = c.clone();
            wrong.keys[1].pose.set("left.ankle", 8.).unwrap();
            assert!(wrong.sample(&b, 12).unwrap().1.peak_left_foot_drift_m > 0.02);
            assert!(
                c.sample_with(&b, 24, || Err(Error::new("cancelled", "stopped", "retry")))
                    .is_err()
            );
            assert!(
                Clip::preset("squat", 120.)
                    .unwrap()
                    .sample(&b, 240)
                    .is_err()
            );
            for clip in CLIPS {
                let seconds = Clip::usual_s(clip);
                let (c, gait) = Clip::named(&b, clip, seconds, 12, None).unwrap();
                c.sample(&b, 12).unwrap();
                assert_eq!(gait.is_some(), Clip::preset(clip, seconds).is_err());
            }
        }
    }
    #[test]
    fn plie_fixes_each_foot_relative_to_the_first_frame() {
        for desc in [
            EXAMPLE_ADULT,
            EXAMPLE_CHILD,
            "26y woman 165cm 60kg",
            "8y boy 128cm 26kg",
        ] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let mut c = Clip::preset("plie", 2.5).unwrap();
            let (samples, r) = c.sample(&b, 24).unwrap();
            assert!(
                r.peak_left_foot_travel_from_start_m < 1e-11
                    && r.peak_right_foot_travel_from_start_m < 1e-11
            );
            // The turned-out stance still differs from the forward bind stance.
            assert!(r.peak_left_foot_drift_m > 0.04 && r.peak_right_foot_drift_m > 0.04);
            assert!(samples[30].frame.heads()[0][2] < samples[0].frame.heads()[0][2] - 0.03);
            for sample in &samples {
                for index in (6..=20).chain(26..=40) {
                    assert!(
                        dist(sample.frame.heads()[index], samples[0].frame.heads()[index]) < 1e-11
                    );
                }
            }
            let p = &mut c.keys[1].pose;
            p.edit("knee=110").unwrap();
            assert_eq!(b.pose(p).unwrap_err().code, "joint_limit");
            p.edit("left.knee=10").unwrap();
            assert!(p.validate().is_err());
            p.edit("knee=0").unwrap();
            p.edit("hip=0").unwrap();
            assert!(p.validate().is_err());
            p.angles_deg.remove("left.hip");
            p.angles_deg.remove("right.hip");
            p.edit("turnout=30").unwrap();
            assert!(c.validate().is_err());
        }
    }

    /// Nobody stares without blinking, whatever they do. Every named motion shuts both eyes fully
    /// at least once in 2.5 s and moves them, the walk included. The face study keys its own
    /// blinks, and the look tests cover standing and waiting, which need longer clips.
    #[test]
    fn every_motion_blinks_and_moves_its_eyes() {
        let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        for &name in CLIPS
            .iter()
            .filter(|&&n| !matches!(n, "face" | "stand" | "wait"))
        {
            let (clip, _) = Clip::named(&b, name, 2.5, 30, None).unwrap();
            assert!(clip.look.is_some(), "{name}");
            let poses: Vec<Pose> = (0..=250)
                .map(|i| clip.pose_at(&b, f64::from(i) * 0.01).unwrap())
                .collect();
            for side in ["left", "right"] {
                let key = format!("{side}.lid_close");
                let most = poses
                    .iter()
                    .map(|p| p.expression.get(&key).copied().unwrap_or(0.))
                    .fold(0., f64::max);
                assert!(most > 0.999, "{name} {side}: lids close to {most}");
            }
            let eyes: Vec<f64> = poses.iter().map(|p| p.angle("eyes")).collect();
            let range = eyes.iter().fold(f64::MIN, |a, &v| a.max(v))
                - eyes.iter().fold(f64::MAX, |a, &v| a.min(v));
            assert!(range > 0.2, "{name}: eyes move {range} degrees");
        }
    }

    /// Empty-handed, the bottom of the squat reaches forward for balance at about shoulder
    /// height, rather than drawing the hands up to the chest.
    #[test]
    fn the_squat_reaches_forward_with_straight_arms() {
        for desc in [EXAMPLE_ADULT, "26y woman 165cm 60kg", EXAMPLE_CHILD] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let scale = b.report().height_m / 1.8;
            let frame = b.pose(&Pose::preset("squat").unwrap()).unwrap();
            for side in ["left", "right"] {
                let at = |joint: &str| {
                    frame
                        .landmark(&b, &format!("{side}.{joint}"))
                        .unwrap()
                        .head_m
                };
                let (shoulder, wrist) = (at("shoulder"), at("wrist"));
                // Anterior is -Y.
                let ahead = shoulder[1] - wrist[1];
                let below = shoulder[2] - wrist[2];
                assert!(ahead > 0.4 * scale, "{desc} {side}: {ahead}");
                assert!(
                    (-0.05..0.2).contains(&(below / scale)),
                    "{desc} {side}: {below}"
                );
            }
        }
    }

    #[test]
    fn hands_stay_on_a_rail_through_a_squat() {
        for desc in [EXAMPLE_ADULT, "26y woman 165cm 60kg", EXAMPLE_CHILD] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let scale = b.report().height_m / 1.8;
            let rail = |side: Side, x: f64| Goal::new(side, [x, -0.36, 1.05].map(|v| v * scale));
            let mut clip = Clip::preset("squat", 2.).unwrap();
            clip.holds.push(Hold {
                goals: vec![rail(Side::Left, 0.2), rail(Side::Right, -0.2)],
                from_s: 0.4,
                to_s: Some(1.6),
                blend_s: 0.3,
            });
            let (samples, r) = clip.sample(&b, 60).unwrap();
            assert!(r.peak_hold_error_mm.unwrap() < crate::REACH_TOLERANCE_MM);
            assert!(
                r.peak_contact_slip_m_s < 0.02,
                "{}",
                r.peak_contact_slip_m_s
            );
            assert!(r.peak_left_foot_drift_m < 0.002);
            for (side, x) in [(Side::Left, 0.2), (Side::Right, -0.2)] {
                let at = |t: f64| {
                    let s = samples
                        .iter()
                        .find(|s| (s.time_s - t).abs() < 1e-9)
                        .unwrap();
                    dist(
                        b.hand_m(&s.frame, side, crate::Site::Palm).unwrap(),
                        rail(side, x).target_m,
                    )
                };
                assert!(at(0.4) < 5e-4 && at(1.) < 5e-4 && at(1.6) < 5e-4);
                assert!(at(0.) > 0.02);
            }
            // No joint may jump when the hold takes over or lets go.
            let peak = r
                .peak_channel_rate_deg_s
                .values()
                .fold(0_f64, |m, &v| m.max(v));
            assert!(peak < 700., "{peak}");
            // The solve at one time never depends on the sampling rate.
            let whole = clip.pose_at(&b, 1.1).unwrap();
            assert_ne!(whole, clip.at(1.1).unwrap());
            let wire = serde_json::to_string(&clip).unwrap();
            let back: Clip = serde_json::from_str(&wire).unwrap();
            assert_eq!(back.holds, clip.holds);
            assert_eq!(back.pose_at(&b, 1.1).unwrap(), whole);
            clip.holds[0].goals[0].target_m[1] = -3.;
            let e = clip.sample(&b, 12).unwrap_err();
            assert_eq!(e.code, "unreachable");
            assert!(e.message.starts_with("At "), "{}", e.message);
            clip.holds[0].goals[0].target_m[1] = -0.35;
            clip.holds.push(clip.holds[0].clone());
            assert_eq!(clip.validate().unwrap_err().code, "invalid_clip");
            // Two holds may not share even one instant, unless both have eased off by then.
            for (blend, ok) in [(0., false), (0.1, true)] {
                for (h, [from, to]) in clip
                    .holds
                    .iter_mut()
                    .zip([[0.4, 0.8], [0.8 + 2. * blend, 1.6]])
                {
                    (h.from_s, h.to_s, h.blend_s) = (from, Some(to), blend);
                }
                assert_eq!(clip.validate().is_ok(), ok, "{blend}");
            }
        }
    }

    #[test]
    fn slip_sees_a_dragged_foot_and_linear_keys_keep_their_rate() {
        let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let mut slide = Pose::preset("stand").unwrap();
        slide.translation_m = [0., -0.5, 0.];
        let clip = Clip {
            keys: vec![
                Key {
                    time_s: 0.,
                    pose: Pose::preset("stand").unwrap(),
                },
                Key {
                    time_s: 1.,
                    pose: slide,
                },
            ],
            easing: Easing::Linear,
            ..Clip::default()
        };
        let (_, r) = clip.sample(&b, 20).unwrap();
        assert!((r.peak_contact_slip_m_s - 0.5).abs() < 1e-9);
        assert!((clip.at(0.25).unwrap().translation_m[1] + 0.125).abs() < 1e-15);
        let (_, still) = Clip::preset("squat", 2.).unwrap().sample(&b, 20).unwrap();
        assert!(still.peak_contact_slip_m_s < 0.01);
    }

    #[test]
    fn malformed_keys() {
        let mut c = Clip::preset("wave", 3.).unwrap();
        c.keys[1].time_s = 0.;
        assert!(c.validate().is_err());
        c.keys.truncate(1);
        assert!(c.validate().is_err());
    }
}
