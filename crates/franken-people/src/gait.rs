//! A level walk against the walking of measured people, over one gait cycle.
//!
//! `gait/level.json` holds means and standard deviations between people at three speeds.
//! `scripts/gait_reference.py` makes it from published curves and names the study. A walk agrees
//! with a curve where it lies within two standard deviations of the mean.
use crate::{
    Body, Clip, Error, Frame, GRAVITY_M_S2, Gait, MassModel, Point, Result, Side, loads::Solver,
    math::*,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const LEVEL: &str = include_str!("gait/level.json");
/// A curve agrees when this share of the cycle lies inside. Nine of ten measured people reach
/// between 67% and 92%, depending on the curve, against the others of their group.
pub const AGREES_PERCENT: f64 = 80.;
/// Walks this much slower or faster than the measured groups are still compared with the nearest.
const BEYOND: f64 = 0.1;

type Curves = BTreeMap<String, Vec<f64>>;

#[derive(Debug, Clone, Deserialize)]
struct Kind {
    unit: String,
    positive: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Steps {
    people: usize,
    step_per_height: [f64; 2],
    steps_per_min: [f64; 2],
}

#[derive(Debug, Clone, Deserialize)]
struct Group {
    steps: Steps,
    people: usize,
    /// Mean and deviation.
    speed_m_s: [f64; 2],
    froude: f64,
    mean: Curves,
    sd: Curves,
}

#[derive(Debug, Clone, Deserialize)]
struct Level {
    source: String,
    data: String,
    surface: String,
    percent: Vec<f64>,
    curves: BTreeMap<String, Kind>,
    speeds: BTreeMap<String, Group>,
}

/// Where a curve lies furthest from the mean, counted in standard deviations.
#[derive(Debug, Clone, Serialize)]
pub struct Furthest {
    pub percent: f64,
    pub value: f64,
    pub mean: f64,
    pub sd: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CurveScore {
    pub curve: String,
    pub unit: String,
    /// What a positive value means.
    pub positive: String,
    pub inside_percent: f64,
    pub agrees: bool,
    /// Root mean square distance from the mean, in the unit of the curve.
    pub off_by: f64,
    /// The same motion with published segment masses. What stays comes from the motion.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inside_percent_with_published_masses: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off_by_with_published_masses: Option<f64>,
    pub furthest: Furthest,
    /// The mean of both legs.
    pub walk: Vec<f64>,
    pub mean: Vec<f64>,
    pub sd: Vec<f64>,
}

/// One number of the walk beside the measured mean and deviation.
#[derive(Debug, Clone, Serialize)]
pub struct StepScore {
    pub what: &'static str,
    pub value: f64,
    pub mean: f64,
    pub sd: f64,
    /// It lies within two standard deviations.
    pub agrees: bool,
    /// People in the smaller of the two groups.
    pub people: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct GaitScore {
    /// Speed squared over leg length times gravity. People and model are matched by it.
    pub froude: f64,
    pub groups: Vec<String>,
    pub source: String,
    pub data: String,
    pub surface: String,
    /// Points of the cycle in percent. It begins as the heel of the same leg lands.
    pub percent: Vec<f64>,
    pub agree: usize,
    pub compared: usize,
    pub curves: Vec<CurveScore>,
    pub steps: Vec<StepScore>,
    /// Curves that only the walk or only the measured people have. They count as no agreement.
    pub missing: Vec<String>,
    pub not_measured: [&'static str; 4],
}

fn level() -> Result<Level> {
    serde_json::from_str(LEVEL).map_err(|e| {
        Error::new(
            "internal",
            format!("The gait reference is damaged: {e}"),
            "Rebuild it with scripts/gait_reference.py.",
        )
    })
}

fn blend(a: &[f64], b: &[f64], t: f64) -> Vec<f64> {
    a.iter().zip(b).map(|(a, b)| a + (b - a) * t).collect()
}

/// The two groups on either side of a Froude number, and how far it lies from the first to the
/// second.
fn nearest(level: &Level, froude: f64) -> Result<([(&String, &Group); 2], f64)> {
    let mut groups: Vec<_> = level.speeds.iter().collect();
    groups.sort_by(|a, b| a.1.froude.total_cmp(&b.1.froude));
    let (Some(slow), Some(fast)) = (groups.first(), groups.last()) else {
        return Err(Error::new(
            "internal",
            "The gait reference has no groups",
            "Rebuild it with scripts/gait_reference.py.",
        ));
    };
    if froude < slow.1.froude * (1. - BEYOND) || froude > fast.1.froude * (1. + BEYOND) {
        return Err(Error::new(
            "outside_model",
            format!(
                "The measured people walked at Froude numbers from {} to {}, and this walk has {froude:.3}",
                slow.1.froude, fast.1.froude
            ),
            "Choose a speed near the comfortable one. Leave out --speed for the default.",
        ));
    }
    let i = groups
        .iter()
        .rposition(|g| g.1.froude <= froude)
        .unwrap_or(0)
        .min(groups.len().saturating_sub(2));
    let (low, high) = (groups[i], groups[(i + 1).min(groups.len() - 1)]);
    let span = high.1.froude - low.1.froude;
    let t = if span > 0. {
        ((froude - low.1.froude) / span).clamp(0., 1.)
    } else {
        0.
    };
    Ok(([low, high], t))
}

/// Mean and deviation of every curve at a Froude number, between the two nearest groups.
fn target(level: &Level, froude: f64) -> Result<(Curves, Curves, Vec<String>)> {
    let ([low, high], t) = nearest(level, froude)?;
    let mix = |pick: fn(&Group) -> &Curves| -> Curves {
        pick(low.1)
            .iter()
            .filter_map(|(k, a)| Some((k.clone(), blend(a, pick(high.1).get(k)?, t))))
            .collect()
    };
    let name = |g: &(&String, &Group)| {
        format!(
            "{}: {} people at {:.2} ± {:.2} m/s",
            g.0, g.1.people, g.1.speed_m_s[0], g.1.speed_m_s[1]
        )
    };
    Ok((
        mix(|g| &g.mean),
        mix(|g| &g.sd),
        vec![name(&low), name(&high)],
    ))
}

/// Step length in body heights and steps a minute, beside those of the measured people. The
/// study measures legs from the front of the pelvis, so leg length would not compare.
fn steps(level: &Level, gait: &Gait, height_m: f64) -> Result<Vec<StepScore>> {
    let ([low, high], t) = nearest(level, gait.froude)?;
    let one = |what, value: f64, pick: fn(&Steps) -> [f64; 2]| {
        let (a, b) = (pick(&low.1.steps), pick(&high.1.steps));
        let [mean, sd] = [0, 1].map(|k| a[k] + (b[k] - a[k]) * t);
        StepScore {
            what,
            value,
            mean,
            sd,
            agrees: (value - mean).abs() <= 2. * sd,
            people: low.1.steps.people.min(high.1.steps.people),
        }
    };
    Ok(vec![
        one(
            "step length in body heights",
            gait.step_length_m / height_m,
            |s| s.step_per_height,
        ),
        one("steps a minute", gait.cadence_steps_min, |s| {
            s.steps_per_min
        }),
    ])
}

/// Share of the points inside two deviations, and the root mean square distance.
fn agreement(walk: &[f64], mean: &[f64], sd: &[f64]) -> (f64, f64) {
    // The last point is the first of the next cycle.
    let n = walk.len() - 1;
    let inside = (0..n)
        .filter(|&i| (walk[i] - mean[i]).abs() <= 2. * sd[i] + 1e-9)
        .count();
    let square: f64 = (0..n).map(|i| (walk[i] - mean[i]).powi(2)).sum();
    (100. * inside as f64 / n as f64, (square / n as f64).sqrt())
}

/// Score curves of one cycle. `swapped` holds the same motion with published segment masses.
fn compare(
    level: &Level,
    froude: f64,
    walk: &Curves,
    swapped: Option<&Curves>,
) -> Result<GaitScore> {
    let (means, sds, groups) = target(level, froude)?;
    let points = level.percent.len();
    let usable = |c: Option<&Vec<f64>>| -> Option<Vec<f64>> {
        c.filter(|v| v.len() == points && points > 1 && v.iter().all(|x| x.is_finite()))
            .cloned()
    };
    let mut names: Vec<&String> = walk.keys().chain(level.curves.keys()).collect();
    names.sort();
    names.dedup();
    let (mut curves, mut missing) = (Vec::new(), Vec::new());
    for name in names {
        let (Some(kind), Some(own), Some(mean), Some(sd)) = (
            level.curves.get(name),
            usable(walk.get(name)),
            usable(means.get(name)),
            usable(sds.get(name)),
        ) else {
            missing.push(name.clone());
            continue;
        };
        let (inside, off_by) = agreement(&own, &mean, &sd);
        let other = swapped
            .and_then(|s| usable(s.get(name)))
            .filter(|_| kind.unit.contains("/kg"))
            .map(|v| agreement(&v, &mean, &sd));
        let far = |i: usize| (own[i] - mean[i]).abs() / sd[i].max(1e-9);
        let worst = (0..points - 1)
            .max_by(|&a, &b| far(a).total_cmp(&far(b)))
            .unwrap_or(0);
        curves.push(CurveScore {
            curve: name.clone(),
            unit: kind.unit.clone(),
            positive: kind.positive.clone(),
            inside_percent: inside,
            agrees: inside >= AGREES_PERCENT,
            off_by,
            inside_percent_with_published_masses: other.map(|o| o.0),
            off_by_with_published_masses: other.map(|o| o.1),
            furthest: Furthest {
                percent: level.percent[worst],
                value: own[worst],
                mean: mean[worst],
                sd: sd[worst],
            },
            walk: own,
            mean,
            sd,
        });
    }
    Ok(GaitScore {
        froude,
        groups,
        source: level.source.clone(),
        data: level.data.clone(),
        surface: level.surface.clone(),
        percent: level.percent.clone(),
        agree: curves.iter().filter(|c| c.agrees).count(),
        compared: curves.len(),
        curves,
        steps: Vec::new(),
        missing,
        not_measured: [
            "power of the joints",
            "swing of the arms",
            "turn of the trunk",
            "rise and sideways shift of the pelvis",
        ],
    })
}

/// Angles of one leg in degrees, with the signs of the reference.
fn angles(f: &Frame, side: Side) -> [(&'static str, f64); 7] {
    let (s, [hip, knee, ankle]) = match side {
        Side::Left => (1., [2, 4, 6]),
        Side::Right => (-1., [22, 24, 26]),
    };
    // How far the lower end of a bone lies in front of its upper end. Forward is -Y.
    let lean = |a: usize, b: usize| {
        let d = sub(f.heads[b], f.heads[a]);
        (-d[1]).atan2(-d[2]).to_degrees()
    };
    let (thigh, shank) = (lean(hip, knee), lean(knee, ankle));
    let left = rot(f.world[0], [1., 0., 0.]);
    let toes = rot(f.world[ankle], [0., -1., 0.]);
    let long = rot(
        crate::rig::inverse(f.world[0]),
        unit(sub(f.heads[knee], f.heads[hip])),
    );
    let foot = toes[2].asin().to_degrees();
    [
        ("pelvis_list", s * left[2].asin().to_degrees()),
        ("pelvis_turn", -s * left[1].asin().to_degrees()),
        ("thigh", thigh),
        ("hip_adduction", (-s * long[0]).asin().to_degrees()),
        ("knee", thigh - shank),
        ("ankle", foot - shank),
        ("foot", foot),
    ]
}

/// Moments that the muscles of one leg give, and the push of the ground on its foot, for each
/// kilogram of the body. A moment here turns the lower part, about axes that point left and back.
fn kinetics(moments: &[Point], push: Point, side: Side, mass_kg: f64) -> [(&'static str, f64); 7] {
    let (s, first) = match side {
        Side::Left => (1., 0),
        Side::Right => (-1., 3),
    };
    let [hip, knee, ankle] = [0, 1, 2].map(|k| mul(moments[first + k], 1. / mass_kg));
    let push = mul(push, 1. / mass_kg);
    [
        ("hip_moment", hip[0]),
        ("hip_side_moment", -s * hip[1]),
        ("knee_moment", -knee[0]),
        ("ankle_moment", ankle[0]),
        ("force_forward", -push[1]),
        ("force_up", push[2]),
        ("force_inward", -s * push[0]),
    ]
}

/// The same body with the published share of mass in each part. None for children, who have none.
fn with_published_masses(body: &Body, model: &MassModel) -> Result<Option<MassModel>> {
    if model.published.is_empty() {
        return Ok(None);
    }
    let own = |name: &str| {
        model
            .segments
            .iter()
            .find(|s| s.key() == name)
            .map_or(0., |s| s.mass_kg)
    };
    let mut known = BTreeMap::new();
    for p in &model.published {
        let kg = p.published * model.mass_kg;
        match p.part {
            // The pelvis takes what the other parts leave.
            "trunk" => {
                let torso = own("torso");
                known.insert("torso".into(), kg * torso / (torso + own("pelvis")));
            }
            "head" => {
                known.insert("head".into(), kg);
            }
            part => {
                for side in ["left", "right"] {
                    known.insert(format!("{side}.{part}"), kg);
                }
            }
        }
    }
    body.mass_model_with(&known).map(Some)
}

/// Curves over one cycle of each leg, averaged over both legs.
fn cycle(
    solver: &Solver,
    percent: &[f64],
    stride_s: f64,
    mass_kg: f64,
    checkpoint: &mut impl FnMut() -> Result<()>,
) -> Result<Curves> {
    let mut out = Curves::new();
    for (side, start) in [(Side::Left, 1.), (Side::Right, 1.5)] {
        for (i, p) in percent.iter().enumerate() {
            checkpoint()?;
            let now = solver.instant((start + p / 100.) * stride_s)?;
            let on = solver.stance(&now);
            if on.legs.len() != 6 {
                return Err(Error::new(
                    "outside_model",
                    "Both feet leave the ground in this walk",
                    "Lower --speed.",
                ));
            }
            let push = (on.ground.iter().filter(|g| g.side == side))
                .fold([0.; 3], |sum, g| add(sum, g.force_n));
            let all = angles(&now.frame, side)
                .into_iter()
                .chain(kinetics(&on.legs, push, side, mass_kg));
            for (name, value) in all {
                let curve = out
                    .entry(name.to_string())
                    .or_insert_with(|| vec![0.; percent.len()]);
                curve[i] += 0.5 * value;
            }
        }
    }
    Ok(out)
}

impl Body {
    /// Compare a walk from `Clip::walk` with measured people who walked at the same Froude number.
    pub fn against_gait(
        &self,
        clip: &Clip,
        gait: &Gait,
        mut checkpoint: impl FnMut() -> Result<()>,
    ) -> Result<GaitScore> {
        let level = level()?;
        let end = clip.keys.last().map_or(0., |k| k.time_s);
        // The right leg begins half a stride later, and the first stride only leads in.
        let least = 2.6 * gait.stride_s;
        let gap = end / (clip.keys.len().max(2) - 1) as f64;
        if end < least || gap > 0.0168 {
            return Err(Error::new(
                "invalid_clip",
                format!(
                    "The comparison needs a walk of {least:.1} s or more with 60 or more frames a second"
                ),
                format!(
                    "Use --seconds {:.1} --fps {:.0}.",
                    least + 0.1,
                    (250. / (least + 0.1)).floor().min(100.)
                ),
            ));
        }
        let solver = Solver::new(self, clip, &[])?;
        let model = self.mass_model()?;
        let mass = model.mass_kg;
        let walk = cycle(
            &solver,
            &level.percent,
            gait.stride_s,
            mass,
            &mut checkpoint,
        )?;
        let swapped = match with_published_masses(self, &model)? {
            Some(m) => Some(cycle(
                &Solver::with(self, clip, &[], m)?,
                &level.percent,
                gait.stride_s,
                mass,
                &mut checkpoint,
            )?),
            None => None,
        };
        let mut score = compare(&level, gait.froude, &walk, swapped.as_ref())?;
        score.steps = steps(&level, gait, self.report().height_m)?;
        Ok(score)
    }

    /// Speed in m/s at which this body walks with a given Froude number.
    pub fn speed_at_froude(&self, froude: f64) -> f64 {
        (froude * GRAVITY_M_S2 * self.report().leg_length_m).sqrt()
    }
}

#[cfg(test)]
#[path = "gait_tests.rs"]
mod tests;
