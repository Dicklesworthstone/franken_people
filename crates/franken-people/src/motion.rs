//! Deterministic, bounded clips with a continuous time API and explicit endpoints.
use crate::{
    Body, Error, Frame, Point, Pose, Result, Support, bounded,
    math::{dist, mix},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const CLIPS: &[&str] = &[
    "squat", "reach", "wave", "plie", "prep", "piano", "violin", "drive",
];
pub const MAX_SAMPLES: usize = 1801;
pub const MAX_KEYS: usize = 256;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub time_s: f64,
    pub pose: Pose,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub keys: Vec<Key>,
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
    }
}

fn edits(mut pose: Pose, changes: &[&str]) -> Result<Pose> {
    for item in changes {
        pose.edit(item)?;
    }
    pose.validate()?;
    Ok(pose)
}

impl Clip {
    pub fn preset(name: &str, duration_s: f64) -> Result<Self> {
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
            "squat" => {
                let down = Pose::preset("squat")?;
                let up = edits(
                    down.clone(),
                    &[
                        "hip=0",
                        "knee=0",
                        "ankle=0",
                        "spine=0",
                        "neck=0",
                        "shoulder=38",
                    ],
                )?;
                add(0., up.clone());
                add(0.5, down);
                add(1., up);
            }
            "reach" => {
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
                        "right.thumb=39",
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
            _ => {
                return Err(Error::new(
                    "unknown_motion",
                    format!("Unknown motion {name:?}"),
                    "Use people presets --json or pass --clip with custom keyframes.",
                ));
            }
        }
        let result = Self { keys };
        result.validate()?;
        Ok(result)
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
                if k.pose.support != prev.pose.support {
                    return Err(Error::new(
                        "invalid_clip",
                        "A change of support needs a separately solved transition",
                        "Use one support mode throughout this clip.",
                    ));
                }
            }
        }
        Ok(())
    }

    fn interpolate(&self, t: f64) -> Pose {
        let i = self.keys.partition_point(|k| k.time_s < t);
        if i == 0 || self.keys[i].time_s == t {
            return self.keys[i].pose.clone();
        }
        let (a, b) = (&self.keys[i - 1], &self.keys[i]);
        pose_between(
            &a.pose,
            &b.pose,
            eased((t - a.time_s) / (b.time_s - a.time_s)),
        )
    }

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
            let rate = 1.875 / (b.time_s - a.time_s);
            for key in a.pose.angles_deg.keys().chain(b.pose.angles_deg.keys()) {
                let v = rate * (a.pose.effective_angle(key) - b.pose.effective_angle(key)).abs();
                let entry = rates.entry(key.clone()).or_default();
                *entry = entry.max(v);
            }
        }
        let mut samples: Vec<Sample> = Vec::with_capacity(n + 1);
        let mut travel = [0_f64; 2];
        let mut peak = [0_f64; 2];
        for (index, time_s) in times.into_iter().enumerate() {
            checkpoint()?;
            let frame = b.pose(&self.interpolate(time_s)).map_err(|mut e| {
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
            samples.push(Sample { time_s, frame });
        }
        let mid = 0.5 * duration;
        let root = b
            .pose(&self.interpolate(mid))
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
            peak_channel_rate_deg_s: rates,
            root_at_midpoint_m: root,
            max_step_s,
        };
        Ok((samples, report))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, parse};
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
            assert_eq!(c.at(1.25).unwrap().angle("left.knee"), 116.);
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
                Clip::preset(clip, 2.).unwrap().sample(&b, 12).unwrap();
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

    #[test]
    fn malformed_keys() {
        let mut c = Clip::preset("wave", 3.).unwrap();
        c.keys[1].time_s = 0.;
        assert!(c.validate().is_err());
        c.keys.truncate(1);
        assert!(c.validate().is_err());
    }
}
