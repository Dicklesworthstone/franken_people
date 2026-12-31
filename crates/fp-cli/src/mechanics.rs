//! Hand targets, timed motions, segment mass, balance and inverse loads.
use crate::{
    args::{Export, Hand, Hands, Loads, Posture, Reach, Subject, Timeline},
    artifact::{checkpoint, output},
};
use asupersync::Cx;
use franken_people::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn usage(message: impl Into<String>, hint: &str) -> Error {
    Error::new("usage", message, hint)
}

pub(crate) fn triple(values: &[f64], flag: &str) -> Result<Point> {
    values.try_into().map_err(|_| {
        usage(
            format!("{flag} takes exactly three coordinates"),
            "Use metres in body axes, for example --left 0.2,-0.4,1.1.",
        )
    })
}

/// Split `name=number`.
fn assignment(text: &str, example: &str) -> Result<(String, f64)> {
    text.split_once('=')
        .and_then(|(k, v)| Some((k.trim().to_string(), v.trim().parse().ok()?)))
        .filter(|(k, v): &(String, f64)| !k.is_empty() && v.is_finite())
        .ok_or_else(|| usage(format!("Cannot read {text:?}"), example))
}

impl Hands {
    fn goals(&self) -> Result<Vec<Goal>> {
        let direction =
            |v: &[f64], flag: &str| (!v.is_empty()).then(|| triple(v, flag)).transpose();
        let palm = direction(&self.facing, "--facing")?;
        let elbow = direction(&self.elbow_toward, "--elbow-toward")?;
        let mut goals = Vec::new();
        for (side, target, flag) in [
            (Side::Left, &self.left, "--left"),
            (Side::Right, &self.right, "--right"),
        ] {
            if target.is_empty() {
                continue;
            }
            goals.push(Goal {
                site: match self.site {
                    Some(Hand::Wrist) => Site::Wrist,
                    Some(Hand::Index) => Site::Index,
                    Some(Hand::Pinch) => Site::Pinch,
                    Some(Hand::Palm) | None => Site::Palm,
                },
                palm,
                elbow,
                ..Goal::new(side, triple(target, flag)?)
            });
        }
        if goals.is_empty() && (palm.is_some() || elbow.is_some() || self.site.is_some()) {
            return Err(usage(
                "A hand option needs a target",
                "Add --left X,Y,Z or --right X,Y,Z in metres.",
            ));
        }
        Ok(goals)
    }
}

/// A motion ready to sample, with its frame rate.
pub(crate) struct Motion {
    pub clip: Clip,
    pub fps: u32,
    pub gait: Option<Gait>,
}

impl Timeline {
    /// Whether the command line says anything about a motion.
    pub(crate) fn given(&self) -> bool {
        let h = &self.hands;
        let hands = [&h.left, &h.right, &h.facing, &h.elbow_toward];
        self.motion.is_some()
            || self.clip.is_some()
            || self.seconds.is_some()
            || self.fps.is_some()
            || self.speed.is_some()
            || self.seed.is_some()
            || self.look.is_some()
            || h.site.is_some()
            || hands.iter().any(|v| !v.is_empty())
    }

    pub(crate) fn motion(&self, input: &Document, body: &Body) -> Result<Motion> {
        let named = self.motion.is_some() || self.seconds.is_some() || self.speed.is_some();
        let (mut clip, saved, gait) = match (&self.clip, &input.clip) {
            (Some(path), _) => {
                let (clip, fps) = crate::input::timeline(path)?;
                (clip, fps, None)
            }
            (None, Some(c)) if !named => (c.clone(), input.fps, None),
            _ => {
                // A speed on its own can only mean a walk.
                let fallback = if self.speed.is_some() {
                    "walk"
                } else {
                    "squat"
                };
                let name = self.motion.as_deref().unwrap_or(fallback);
                let (clip, gait) = Clip::named(
                    body,
                    name,
                    self.seconds.unwrap_or(Clip::usual_s(name)),
                    self.fps.unwrap_or(24),
                    self.speed,
                )?;
                (clip, None, gait)
            }
        };
        if let Some(seed) = self.seed {
            let Some(alive) = &mut clip.alive else {
                return Err(usage(
                    "A seed needs a living stand",
                    "Use it with --motion stand or --motion wait.",
                ));
            };
            alive.seed = seed;
            if let Some(look) = &mut clip.look {
                look.seed = seed;
            }
        }
        if let Some(seed) = self.look {
            let look = clip.look.get_or_insert_with(|| Look::new(seed));
            look.seed = seed;
            // The expression study already keys both blinks. An extra one
            // can straddle frame zero or interrupt a commanded close.
            if self.motion.as_deref() == Some("face") {
                look.blinks_per_min = 0.;
            }
        }
        let goals = self.hands.goals()?;
        if !goals.is_empty() {
            clip.holds.push(Hold {
                goals,
                from_s: 0.,
                to_s: None,
                blend_s: 0.,
            });
        }
        Ok(Motion {
            clip,
            fps: self.fps.or(saved).unwrap_or(24),
            gait,
        })
    }
}

/// Samples for a moving head study. A pose and a motion exclude each other.
pub(crate) fn portrait_motion(
    cx: &Cx,
    input: &Document,
    body: &Body,
    posture: &Posture,
    time: &Timeline,
) -> Result<(Vec<Sample>, MotionReport)> {
    if posture.given() {
        return Err(usage(
            "A portrait takes either a pose or a motion",
            "Use --set for one pose, or --motion or --clip for a moving head.",
        ));
    }
    let named = time.motion.is_some() || time.clip.is_some() || time.speed.is_some();
    if !named && input.clip.is_none() {
        return Err(usage(
            "This portrait has no motion to play",
            "Add --motion walk or --clip turn.json.",
        ));
    }
    let m = time.motion(input, body)?;
    m.clip.sample_with(body, m.fps, || checkpoint(cx))
}

pub(crate) fn animate(
    cx: &Cx,
    export: &Export,
    time: &Timeline,
    verify_sole_hold: bool,
    dry: bool,
) -> Result<Value> {
    let input = export.document()?;
    let body = input.body()?;
    let m = time.motion(&input, &body)?;
    if verify_sole_hold
        && (m.gait.is_some() || m.clip.keys.iter().any(|k| k.pose.support != Support::Both))
    {
        return Err(usage(
            "Sole verification requires both feet planted throughout the clip",
            "Try --motion squat or remove --verify-sole-hold for unverified playback.",
        ));
    }
    let (samples, report) = m.clip.sample_with(&body, m.fps, || checkpoint(cx))?;
    let mut doc = json!({"schema":MOTION_SCHEMA,"model":MODEL_VERSION,"basis_sha256":BASIS_SHA256,"request":body.person().request,"appearance":body.appearance(),"clip":m.clip,"fps":m.fps,"report":report});
    add_playback(&mut doc["report"], &samples)?;
    let artifact =
        crate::artifact::motion_output(cx, export, &body, &samples, doc, dry, verify_sole_hold)?;
    let mut data = json!({"person":body.person(),"fit":body.report(),"motion":report,"appearance":body.appearance(),"artifact":artifact});
    data["sole_hold"] = json!(if verify_sole_hold {
        "verified"
    } else {
        "unverified"
    });
    if let Some(gait) = m.gait {
        data["gait"] = json!(gait);
    }
    add_playback(&mut data, &samples)?;
    Ok(data)
}

pub(crate) fn reach(
    cx: &Cx,
    export: &Export,
    posture: &Posture,
    r: &Reach,
    dry: bool,
) -> Result<Value> {
    let input = export.document()?;
    let start = posture.evaluate(&input)?;
    let goals = r.hands.goals()?;
    if goals.is_empty() {
        return Err(usage(
            "Give at least one hand target",
            "Try people reach --example adult --left 0.2,-0.4,1.2 --json.",
        ));
    }
    let body = input.body()?;
    checkpoint(cx)?;
    let (pose, mut report) = if r.nearest {
        body.reach(&start, &goals, !r.arms_only)?
    } else {
        body.reach_exact(&start, &goals, !r.arms_only)?
    };
    let steps = report.trace.len();
    if !r.trace {
        report.trace.clear();
    }
    let frame = body.pose(&pose)?;
    let drift = frame.contact_drift_m(&body)?;
    let sunk = body.ground_penetration_m(&frame)?;
    let doc = json!({"schema":SUBJECT_SCHEMA,"request":body.person().request,"pose":pose,"appearance":body.appearance(),"model":MODEL_VERSION,"basis_sha256":BASIS_SHA256});
    let artifact = output(cx, export, &body, &[Sample { time_s: 0., frame }], doc, dry)?;
    let mut reach = json!(report);
    if !r.trace {
        reach["trace"] = json!({"steps":steps,"omitted":"Pass --trace to include every step."});
    }
    Ok(
        json!({"person":body.person(),"fit":body.report(),"appearance":body.appearance(),"pose":pose,"reach":reach,"tolerance_mm":REACH_TOLERANCE_MM,
        "axes":"X left, Y posterior, Z up","units":"m","foot_drift_m":drift,"ground_penetration_m":sunk,"artifact":artifact,
        "qualification":"The solver keeps joint limits. It does not check the hand or arm against the body or other objects."}),
    )
}

pub(crate) fn mass(subject: &Subject, segments: &[String]) -> Result<Value> {
    let body = subject.body()?;
    let mut known = BTreeMap::new();
    for text in segments {
        let hint = "Use --segment left.thigh=9.2, in kilograms.";
        let (name, kg) = assignment(text, hint)?;
        if known.insert(name.clone(), kg).is_some() {
            return Err(usage(format!("{name} appears twice"), hint));
        }
    }
    let model = body.mass_model_with(&known)?;
    Ok(
        json!({"id":body.person().id,"posture":"fitted_bind","units":{"mass":"kg","length":"m","inertia":"kg m2"},
        "axes":"X left, Y posterior, Z up","supplied_kg":known,"mass":model,
        "qualification":"Segments follow the skin surface. Density is uniform, apart from supplied masses. Real lungs are lighter and bone is heavier. Compare the published adult fractions, which give the thighs more mass and the trunk less."}),
    )
}

pub(crate) fn balance(subject: &Subject, posture: &Posture) -> Result<Value> {
    let (body, pose) = subject.posed(posture)?;
    let report = body.balance(&body.pose(&pose)?)?;
    Ok(json!({"id":body.person().id,"pose":pose,"balance":report,
        "qualification":"Static balance on a level ground at z = 0. Seats, rails and muscle strength are not included."}))
}

/// Read `joint=from:to:step` into a joint and at most 361 angles.
fn sweep_angles(text: &str) -> Result<(&str, Vec<f64>)> {
    let read = || {
        let (joint, range) = text.split_once('=')?;
        let range: Vec<f64> = range
            .split(':')
            .map(|x| x.trim().parse().ok())
            .collect::<Option<_>>()?;
        let [from, to, step] = range.try_into().ok()?;
        let steps = ((to - from) / step + 1e-9).floor();
        // A missing number or a zero step fails this test too.
        (step > 0. && (0. ..=360.).contains(&steps))
            .then(|| (0..=steps as usize).map(|i| from + step * i as f64))
            .map(|angles| (joint.trim(), angles.collect()))
    };
    read().ok_or_else(|| {
        usage(
            format!("Cannot read the sweep {text:?}"),
            "Use --sweep knee=0:120:5, in degrees, with at most 361 angles.",
        )
    })
}

pub(crate) fn muscles(subject: &Subject, posture: &Posture, sweep: Option<&str>) -> Result<Value> {
    let (body, mut pose) = subject.posed(posture)?;
    let legs = muscle::LegMuscles::new(&body)?;
    let report = match sweep {
        None => json!(legs.at(&body.pose(&pose)?)?),
        Some(text) => {
            let (joint, angles) = sweep_angles(text)?;
            let mut samples = Vec::with_capacity(angles.len());
            for angle in angles {
                pose.edit(&format!("{joint}={angle}"))?;
                let at = legs.at(&body.pose(&pose)?)?;
                samples.push(json!({"angle_deg":angle,"legs":at}));
            }
            json!({"joint":joint,"samples":samples})
        }
    };
    let key = if sweep.is_some() { "sweep" } else { "legs" };
    let units = json!({"force":"N","moment":"N m","length":"m","area":"m2"});
    Ok(
        json!({"id":body.person().id,"units":units,"pose":pose,key:report,
        "not_drawn":muscle::NOT_DRAWN,"tension_pa":muscle::TENSION_PA,
        "table":muscle::MUSCLES,"sources":muscle::SOURCES,
        "qualification":"Published averages scaled to this body, at full effort while holding still. Not a measurement of this person or a strength check. Muscles in not_drawn are left out, so bending the hip and lifting the foot come out too weak. Passive stretch and movement speed are not included."}),
    )
}

pub(crate) fn strengths(
    subject: &Subject,
    actions: &[String],
    angles: &[f64],
    speeds: &[f64],
) -> Result<Value> {
    use strength::{Action, strongest, torque};
    let person = subject.request()?.resolve()?;
    let named: Vec<_> = actions
        .iter()
        .map(|a| Action::named(a))
        .collect::<Result<_>>()?;
    let all = if named.is_empty() {
        Action::ALL.to_vec()
    } else {
        named.clone()
    };
    let (mut torques, mut refused) = (Vec::new(), Vec::new());
    for action in all {
        let rows: Result<Vec<_>> = speeds
            .iter()
            .flat_map(|&speed| {
                if angles.is_empty() {
                    vec![strongest(&person, action, speed)]
                } else {
                    let at = |&angle: &f64| torque(&person, action, angle, speed);
                    angles.iter().map(at).collect()
                }
            })
            .collect();
        match rows {
            Ok(rows) => torques.extend(rows),
            // Whoever asks for one action gets its refusal as the answer.
            Err(e) if e.code != "outside_model" || !named.is_empty() => return Err(e),
            Err(e) => refused.push(json!({"action":action,"reason":e.message,"hint":e.hint})),
        }
    }
    Ok(
        json!({"id":person.id,"units":{"torque":"N m","angle":"deg","speed":"deg/s"},
        "torques":torques,"not_tested":refused,"sources":strength::SOURCES,
        "qualification":"Averages of small groups of healthy people at full effort, scaled to this person's size. No measurement of this person and no assurance that a load is safe. The pull of stretched tissue is not included. No usable data was found for bending the trunk forward, sideways or round, for the neck, for turning the hip, or for single directions of an adult's shoulder."}),
    )
}

pub(crate) fn loads(cx: &Cx, l: &Loads) -> Result<Value> {
    let input = l.subject.document()?;
    let body = input.body()?;
    let m = l.timeline.motion(&input, &body)?;
    let mut carried = Vec::new();
    for text in &l.carry {
        let hint = "Use --carry left=5 --carry right=5, in kilograms.";
        let (name, mass_kg) = assignment(text, hint)?;
        let sides: &[Side] = match name.as_str() {
            "left" => &[Side::Left],
            "right" => &[Side::Right],
            "both" => &[Side::Left, Side::Right],
            _ => return Err(usage(format!("{name:?} is not a hand"), hint)),
        };
        carried.extend(sides.iter().map(|&side| Carry { side, mass_kg }));
    }
    let mut report = body.loads(&m.clip, m.fps, &carried, || checkpoint(cx))?;
    if !l.history {
        report.history.clear();
    }
    let mut data = json!({"id":body.person().id,"units":{"force":"N","moment":"N m","length":"m","mass":"kg"},
        "axes":"X left, Y posterior, Z up","fps":m.fps,"loads":report,
        "qualification":"Loads that this authored motion would need. Not a measurement, a strength check or an injury estimate."});
    if l.against.is_some() {
        let Some(gait) = &m.gait else {
            return Err(usage(
                "Only a walk can be compared with measured gait",
                "Use --motion walk --seconds 3 --fps 100 --against gait.",
            ));
        };
        data["against"] = json!(body.against_gait(&m.clip, gait, || checkpoint(cx))?);
    }
    if let Some(gait) = m.gait {
        data["gait"] = json!(gait);
    }
    Ok(data)
}
