//! A person who stands is never quite still. The body sways over the feet, breathes, and now and
//! then moves its weight to the other leg.
//!
//! The sway is that of an upright pendulum which the ankles hold up a moment too late, shaken by
//! slow noise. Its five numbers per direction were fitted to force plate records of 47 healthy
//! young adults (see docs/standing.md). The noise is a sum of waves that fit the length of the
//! clip, so a clip starts again without a jump.
use crate::{
    Body, Error, GRAVITY_M_S2, Point, Pose, Result, Support, bounded, math::*, rig::inverse,
    shape::smooth,
};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Waves above this frequency carry less than a thousandth of the sway.
const FASTEST_HZ: f64 = 3.;
/// Breaths per minute for a body of 70 kg and air per kilogram. Mendes and others 2020 measured
/// 15.7 and 0.84 l in 31 seated men, 16.7 and 0.53 l in 52 women. Smaller bodies breathe faster:
/// we take the fourth root of the mass.
const BREATHS_PER_MIN: f64 = 16.;
const BREATH_L_PER_KG: f64 = 0.009;
/// Share of a breath that goes in, from the same people.
const IN: f64 = 0.41;
/// What a clip says about itself.
pub(crate) const NOTE: &str = "Sway of a pendulum with a late answer, fitted to force plate records of 47 healthy young adults who stood still (Santos and Duarte 2016). Rate and depth of the breath follow 83 seated adults (Mendes and others 2020). Not measured on this person.";
/// Seconds that a change of legs takes.
const SHIFT_S: f64 = 1.7;
/// Young adults change their stand about twice a minute, and mostly come back (Duarte and
/// others 1999 and 2000). A clip needs room for one such pair.
const PAIR_S: f64 = 30.;
const LEAST_S: f64 = 9.;
/// Share of the way from the middle to a foot that the weight goes over to that side.
const OVER: [f64; 2] = [0.55, 0.8];
/// Drop of the pelvis on the free side at a full shift, and the part of it that the trunk
/// bends back.
const LIST_DEG: f64 = 6.;
const UPRIGHT: f64 = 0.85;
/// Bend of the straighter knee. A straight one could not follow a shift.
const SOFT_KNEE_DEG: f64 = 3.;
/// Difference between the knees over which the one takes this role from the other.
const KNEES_DEG: f64 = 2.;

/// Living motion on top of the keys of a clip whose feet stay on the ground.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alive {
    /// Any whole number. The same one gives the same motion.
    pub seed: u64,
    /// Move the weight from leg to leg.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shifts: bool,
    /// Size of the sway beside that of an average person. Zero stands still.
    #[serde(default = "one")]
    pub sway: f64,
    /// Zero holds the breath. A usual rate for the size of the body when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub breaths_per_min: Option<f64>,
}

fn one() -> f64 {
    1.
}

/// What the motion needs to know about a body.
#[derive(Clone, Copy)]
pub(crate) struct Build {
    /// Centre of mass above the ankles.
    height_m: f64,
    breath_l: f64,
    breaths_per_min: f64,
}

/// Pendulum with a late answer. Stiffness and damping are shares of what gravity pulls.
struct Hold {
    /// Size of the noise in metres per root of a hertz.
    gain: f64,
    stiffness: f64,
    damping_s: f64,
    delay_s: f64,
    corner_hz: f64,
}

const FORWARD: Hold = Hold {
    gain: 0.001_876,
    stiffness: 1.2906,
    damping_s: 0.4658,
    delay_s: 0.1568,
    corner_hz: 0.1894,
};
const SIDEWAYS: Hold = Hold {
    gain: 0.001_028,
    stiffness: 1.3135,
    damping_s: 0.4479,
    delay_s: 0.1506,
    corner_hz: 0.2496,
};

impl Hold {
    /// Size of the wave of the centre of mass at one frequency, in metres. `fall` is the square
    /// of the rate at which the body would tip over by itself.
    fn wave_m(&self, hz: f64, fall: f64, length_s: f64) -> f64 {
        let w = TAU * hz;
        let (sin, cos) = (w * self.delay_s).sin_cos();
        let real = -w * w / fall - 1. + self.stiffness * cos + self.damping_s * w * sin;
        let imaginary = self.damping_s * w * cos - self.stiffness * sin;
        let noise = self.gain / (1. + (hz / self.corner_hz).powi(2)).sqrt();
        (2. / length_s).sqrt() * noise / real.hypot(imaginary)
    }
}

/// Numbers between 0 and 1 that depend on nothing but the seed.
pub(crate) struct Draw(pub(crate) u64);

impl Draw {
    pub(crate) fn next(&mut self) -> f64 {
        // SplitMix64, Steele, Lea and Flood 2014.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }
    pub(crate) fn between(&mut self, [low, high]: [f64; 2]) -> f64 {
        low + (high - low) * self.next()
    }
}

/// From 0 to 1 with no speed and no push at either end.
pub(crate) fn ease(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * x * (10. + x * (-15. + 6. * x))
}

/// What the body does at one time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Now {
    /// Centre of mass from its resting place, to the left and to the back, in metres.
    pub sway_m: [f64; 2],
    /// Lean of the trunk to the front, in radians.
    pub lean: f64,
    /// Air in the lungs above the resting level, in litres.
    pub breath_l: f64,
    /// Which leg carries the weight: 1 is the left alone, −1 the right.
    pub side: f64,
}

impl Alive {
    pub fn new(seed: u64, shifts: bool) -> Self {
        Self {
            seed,
            shifts,
            sway: 1.,
            breaths_per_min: None,
        }
    }

    pub(crate) fn validate(&self, length_s: f64) -> Result<()> {
        bounded("sway", self.sway, 0., 5.)?;
        if let Some(rate) = self.breaths_per_min {
            bounded("breaths_per_min", rate, 0., 60.)?;
        }
        if self.shifts && length_s < LEAST_S {
            return Err(Error::new(
                "invalid_clip",
                format!("Weight cannot go to the other leg and back in {length_s} s"),
                format!("Use at least {LEAST_S} s, or stand without shifts."),
            ));
        }
        Ok(())
    }

    /// Motion at one time of a clip that repeats after `length_s`.
    pub(crate) fn at(&self, t: f64, length_s: f64, build: Build) -> Now {
        let mut draw = Draw(self.seed);
        // A body that turns about its ankles has about a tenth more inertia than a point.
        let fall = GRAVITY_M_S2 / (1.1 * build.height_m);
        let waves = (FASTEST_HZ * length_s).floor() as u32;
        let mut sway_m = [0.; 2];
        let mut lean = 0.;
        for k in 1..=waves.max(1) {
            let hz = f64::from(k) / length_s;
            let mut wave = |hold: &Hold| {
                let phase = draw.next() + hz * t;
                self.sway * hold.wave_m(hz, fall, length_s) * (TAU * phase).sin()
            };
            let [side, back] = [&SIDEWAYS, &FORWARD].map(&mut wave);
            sway_m = [sway_m[0] + side, sway_m[1] + back];
            // Below 1 Hz the ankles sway the body as one piece. Above it the hips turn the trunk
            // against the legs (Creath and others 2005).
            lean -= (1. - 2. * smooth(hz, 0.8, 1.2)) * back / build.height_m;
        }
        Now {
            sway_m,
            lean,
            breath_l: build.breath_l
                * self.breath(
                    t,
                    length_s,
                    self.breaths_per_min.unwrap_or(build.breaths_per_min),
                ),
            side: self.side(t, length_s),
        }
    }

    /// Depth of the breath from 0 to about 1.
    fn breath(&self, t: f64, length_s: f64, per_min: f64) -> f64 {
        let count = (length_s * per_min / 60.).round() as usize;
        if count == 0 {
            return 0.;
        }
        let mut draw = Draw(self.seed ^ 0x6272_6561_7468);
        let sizes: Vec<[f64; 2]> = (0..count)
            .map(|_| [draw.between([0.9, 1.1]), draw.between([0.88, 1.12])])
            .collect();
        let whole: f64 = sizes.iter().map(|s| s[0]).sum();
        let mut at = (t / length_s).rem_euclid(1.) * whole;
        for [long, deep] in sizes {
            if at < long {
                let x = at / long;
                return deep
                    * if x < IN {
                        ease(x / IN)
                    } else {
                        1. - ease((x - IN) / (1. - IN))
                    };
            }
            at -= long;
        }
        0.
    }

    fn side(&self, t: f64, length_s: f64) -> f64 {
        if !self.shifts {
            return 0.;
        }
        let count = 2 * (length_s / PAIR_S).round().max(1.) as usize;
        let mut draw = Draw(self.seed ^ 0x0073_6869_6674);
        let start = if draw.next() < 0.5 { 1. } else { -1. };
        let stops: Vec<[f64; 2]> = (0..count)
            .map(|i| {
                let sign = if i % 2 == 0 { start } else { -start };
                let when = (i as f64 + draw.between([0.32, 0.68])) / count as f64;
                [when * length_s, sign * draw.between(OVER)]
            })
            .collect();
        // Before its first change the weight rests where the last one of the round before put it.
        let mut side = stops[count - 1][1];
        for [when, to] in stops {
            side += (to - side) * ease((t - when) / SHIFT_S + 0.5);
        }
        side
    }
}

/// The legs of a stand: angles in the order in which the solver moves them.
const LEG: [&str; 6] = ["hip", "hip_out", "turnout", "knee", "ankle", "invert"];
const UNKNOWNS: usize = 15;

impl Body {
    // Use the same effective mass for the depth and frequency of breathing.
    fn breathing_mass_kg(&self) -> f64 {
        let person = &self.person;
        person.request.mass_kg.min(22. * person.height_m.powi(2))
    }

    pub(crate) fn quiet_breath_l(&self) -> f64 {
        BREATH_L_PER_KG * self.breathing_mass_kg()
    }

    fn build(&self, height_m: f64) -> Build {
        Build {
            height_m,
            breath_l: self.quiet_breath_l(),
            breaths_per_min: BREATHS_PER_MIN * (70. / self.breathing_mass_kg()).powf(0.25),
        }
    }

    /// The pose at one time of a living stand. Both feet stay exactly where the pose has them.
    pub(crate) fn alive(&self, pose: &Pose, how: &Alive, t: f64, length_s: f64) -> Result<Pose> {
        let stance = self.stance()?;
        let mut base = pose.clone();
        let rest = self.articulate(&base)?;
        let ankles = [6, 26].map(|j| (rest.heads()[j], rest.world[j]));
        let weight = stance.weight_in(self, &rest);
        let height = weight[2] - 0.5 * (ankles[0].0[2] + ankles[1].0[2]);
        let now = how.at(t, length_s, self.build(height));

        // Side one stands on the left. The free hip drops and the trunk bends back.
        let list = LIST_DEG * now.side;
        base.support = Support::Free;
        base.translation_m = rest.shift;
        for (key, by) in [
            ("pelvis_list", -list),
            ("lean", UPRIGHT * list),
            ("pelvis", now.lean.to_degrees()),
        ] {
            let angle = base.angle(key) + by;
            base.set(key, angle)?;
        }
        base.breath_l += now.breath_l;
        let middle = 0.5 * (ankles[0].0[0] + ankles[1].0[0]);
        let half = 0.5 * (ankles[0].0[0] - ankles[1].0[0]);
        let away = weight[0] + (middle - weight[0]) * now.side.abs();
        let goal = [
            away + half * now.side + now.sway_m[0],
            weight[1] + now.sway_m[1],
        ];

        let miss = |p: &Pose| -> Result<[f64; UNKNOWNS]> {
            let f = self.articulate(p)?;
            let mut out = [0.; UNKNOWNS];
            for (i, (place, turned)) in ankles.iter().enumerate() {
                let j = [6, 26][i];
                let off = sub(f.heads()[j], *place);
                let q = compose(f.world[j], inverse(*turned));
                let sign = 2. * q.w.signum();
                out[6 * i..6 * i + 6].copy_from_slice(&[
                    off[0],
                    off[1],
                    off[2],
                    sign * q.x,
                    sign * q.y,
                    sign * q.z,
                ]);
            }
            let here = stance.weight_in(self, &f);
            out[12] = here[0] - goal[0];
            out[13] = here[1] - goal[1];
            // The free hip drops, so that knee gives way. The straighter one keeps its bend: this
            // is a minimum of both without a corner.
            let [l, r] = ["left.knee", "right.knee"].map(|k| p.angle(k) / KNEES_DEG);
            let least = l.min(r) - (0.5 * (1. + (-(l - r).abs()).exp())).ln();
            out[14] = (KNEES_DEG * least - SOFT_KNEE_DEG).to_radians();
            Ok(out)
        };
        settle(&mut base, miss)?;
        base.validate().map_err(|mut e| {
            e.message = format!("Standing at {t:.2} s. {}", e.message);
            e
        })?;
        Ok(base)
    }
}

/// Move the unknowns of a pose by small steps, as angles in degrees or as a shift in metres.
fn moved(pose: &Pose, by: &[f64; UNKNOWNS]) -> Pose {
    let mut out = pose.clone();
    for (side, steps) in ["left", "right"].into_iter().zip(by.chunks(6)) {
        for (name, step) in LEG.into_iter().zip(steps) {
            *out.angles_deg.entry(format!("{side}.{name}")).or_insert(0.) += step.to_degrees();
        }
    }
    let shift: Point = [by[12], by[13], by[14]];
    out.translation_m = add(out.translation_m, shift);
    out
}

/// Newton steps from the pose itself until nothing is off by more than a nanometre.
fn settle(pose: &mut Pose, miss: impl Fn(&Pose) -> Result<[f64; UNKNOWNS]>) -> Result<()> {
    const STEP: f64 = 1e-5;
    let size = |off: &[f64; UNKNOWNS]| off.iter().fold(0_f64, |m, v| m.max(v.abs()));
    let mut off = miss(pose)?;
    let mut slopes = Vec::new();
    for _ in 0..40 {
        if size(&off) < 1e-9 {
            return Ok(());
        }
        if slopes.is_empty() {
            slopes = vec![vec![0.; UNKNOWNS + 1]; UNKNOWNS];
            for k in 0..UNKNOWNS {
                let mut by = [0.; UNKNOWNS];
                by[k] = STEP;
                let there = miss(&moved(pose, &by))?;
                for (row, (a, b)) in slopes.iter_mut().zip(there.iter().zip(&off)) {
                    row[k] = (a - b) / STEP;
                }
            }
        }
        let mut rows = slopes.clone();
        for (row, v) in rows.iter_mut().zip(&off) {
            row[UNKNOWNS] = -v;
        }
        let Some(by) = eliminate(rows) else {
            break;
        };
        *pose = moved(pose, &by);
        let before = size(&off);
        off = miss(pose)?;
        // Old slopes serve as long as every step takes away most of what is off.
        if size(&off) > 0.2 * before {
            slopes.clear();
        }
    }
    if size(&off) < 1e-7 {
        return Ok(());
    }
    Err(Error::new(
        "unreachable",
        "The legs cannot hold this stand",
        "Start from a pose with both feet flat below the hips.",
    ))
}

/// Gauss elimination with the largest pivot of each column.
fn eliminate(mut rows: Vec<Vec<f64>>) -> Option<[f64; UNKNOWNS]> {
    for k in 0..UNKNOWNS {
        let pivot = (k..UNKNOWNS).max_by(|&a, &b| rows[a][k].abs().total_cmp(&rows[b][k].abs()))?;
        rows.swap(k, pivot);
        let top = rows[k].clone();
        if top[k].abs() < 1e-9 {
            return None;
        }
        for (i, row) in rows.iter_mut().enumerate() {
            if i != k {
                let share = row[k] / top[k];
                for (v, t) in row.iter_mut().zip(&top).skip(k) {
                    *v -= share * t;
                }
            }
        }
    }
    let mut out = [0.; UNKNOWNS];
    for (k, v) in out.iter_mut().enumerate() {
        *v = rows[k][UNKNOWNS] / rows[k][k];
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Clip, Side, math::dist, parse};

    const ADULT: Build = Build {
        height_m: 0.93,
        breath_l: 0.5,
        breaths_per_min: BREATHS_PER_MIN,
    };
    const PEOPLE: [&str; 4] = [
        "26y man 178cm 74kg",
        "26y woman 165cm 60kg",
        "45y man 185cm 110kg",
        "20y woman 158cm 48kg",
    ];

    fn body(text: &str) -> Body {
        Body::fit(&parse(text).unwrap()).unwrap()
    }

    /// Deviation forward and sideways and mean speed of the centre of mass, in mm and mm/s.
    fn sway(alive: &Alive, seconds: f64) -> [f64; 3] {
        let at = |i: usize| alive.at(i as f64 * 0.01, seconds, ADULT).sway_m;
        let points: Vec<_> = (0..(seconds * 100.) as usize).map(at).collect();
        let deviation = |k: usize| {
            (points.iter().map(|p| p[k] * p[k]).sum::<f64>() / points.len() as f64).sqrt()
        };
        let way: f64 = points
            .windows(2)
            .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
            .sum();
        [deviation(1), deviation(0), way / seconds].map(|v| 1000. * v)
    }

    /// The middle half of 141 records has 2.5 to 4.3 mm forward and 1.6 to 3.0 mm sideways at
    /// the feet. The centre of mass moves a little less than the pressure below them.
    #[test]
    fn sway_has_the_size_of_real_people() {
        for seed in 0..20 {
            let mut alive = Alive::new(seed, false);
            let [ahead, across, speed] = sway(&alive, 30.);
            assert!((2.2..4.3).contains(&ahead), "{seed}: {ahead}");
            assert!((1.4..3.).contains(&across), "{seed}: {across}");
            assert!((2.0..9.6).contains(&speed), "{seed}: {speed}");
            alive.sway = 2.;
            assert!(sway(&alive, 30.)[0] > 4.4, "twice the sway is too much");
            alive.sway = 0.;
            assert_eq!(sway(&alive, 30.), [0.; 3]);
        }
    }

    #[test]
    fn a_clip_starts_again_without_a_jump() {
        for seed in [1, 7, 2026] {
            for length in [9., 30., 41.5] {
                let alive = Alive::new(seed, true);
                let at = |t: f64| alive.at(t, length, ADULT);
                let list = |n: Now| {
                    [
                        n.sway_m[0],
                        n.sway_m[1],
                        n.lean,
                        0.01 * n.breath_l,
                        0.1 * n.side,
                    ]
                };
                let h = 1e-4;
                let [before, end, start, after] = [length - h, length, 0., h].map(|t| list(at(t)));
                for k in 0..5 {
                    assert!((end[k] - start[k]).abs() < 1e-9, "{seed} {length} {k}");
                    let turn = (end[k] - before[k]) - (after[k] - start[k]);
                    assert!(turn.abs() / h < 1e-4, "{seed} {length} {k}: {}", turn / h);
                }
            }
        }
        let same = |seed| Alive::new(seed, true).at(3., 30., ADULT);
        assert_eq!(same(4), same(4));
        assert_ne!(same(4), same(5));
    }

    /// Within one deviation of the men and women that were measured. A child is quicker.
    #[test]
    fn small_bodies_breathe_faster_and_less() {
        let of = |text: &str| body(text).build(0.9);
        let [man, woman, child] = [
            "26y man 178cm 74kg",
            "26y woman 165cm 60kg",
            "6y girl 116cm 21kg",
        ]
        .map(of);
        for (b, rate, air) in [
            (man, 10.2..21.1, 0.39..1.29),
            (woman, 12.1..21.4, 0.3..0.76),
        ] {
            assert!(rate.contains(&b.breaths_per_min) && air.contains(&b.breath_l));
        }
        assert!(child.breaths_per_min > 1.2 * man.breaths_per_min && child.breath_l < 0.25);
        let mut held = Alive::new(3, false);
        held.breaths_per_min = Some(0.);
        assert_eq!(held.at(2., 30., ADULT).breath_l, 0.);
        // Sixteen breaths a minute.
        let breathing = Alive::new(3, false);
        let air: Vec<f64> = (0..3000)
            .map(|i| breathing.at(f64::from(i) * 0.01, 30., ADULT).breath_l)
            .collect();
        let peaks = air
            .windows(3)
            .filter(|w| w[1] > w[0] && w[1] >= w[2])
            .count();
        assert_eq!(peaks, 8);
        assert!(air.iter().all(|v| (0.0..0.57).contains(v)));
    }

    #[test]
    fn a_quiet_breath_carries_narrow_and_broad_shoulders_by_the_same_share_of_stature() {
        for text in [
            "30y woman 160cm 48kg",
            "55y man 175cm 120kg",
            crate::EXAMPLE_CHILD,
        ] {
            let b = body(text);
            let mut pose = Pose::preset("stand").unwrap();
            let rest = b.pose(&pose).unwrap();
            let height = b.person.height_m;
            pose.breath_l = b.build(height).breath_l;
            let raised = b.pose(&pose).unwrap();
            pose.breath_l = 3.;
            let deep = b.pose(&pose).unwrap();
            assert_eq!(deep.breath_l, pose.breath_l);
            for side in [Side::Left, Side::Right] {
                let up = raised.heads()[side.arm()][2] - rest.heads()[side.arm()][2];
                let expected = 0.002 * height / 1.8;
                assert!((up / expected - 1.).abs() < 0.05, "{text} {side:?}: {up} m");
                let extra = deep.heads()[side.arm()][2] - rest.heads()[side.arm()][2];
                assert!(
                    extra > up && extra < 2. * expected,
                    "{text} {side:?}: {extra} m"
                );
            }
        }
    }

    /// The body leans as one piece in slow sway, so the head goes further than the middle.
    #[test]
    fn the_trunk_leans_with_the_legs_and_the_shoulders_rise() {
        let still = Alive::new(5, false);
        let both: Vec<_> = (0..3000)
            .map(|i| still.at(f64::from(i) * 0.01, 30., ADULT))
            .map(|n| (n.lean, -n.sway_m[1] / ADULT.height_m))
            .collect();
        let sum = |f: fn(&(f64, f64)) -> f64| both.iter().map(f).sum::<f64>();
        let together = sum(|(a, b)| a * b) / (sum(|(a, _)| a * a) * sum(|(_, b)| b * b)).sqrt();
        assert!((0.9..1.).contains(&together), "{together}");

        let b = body(PEOPLE[0]);
        let mut pose = Pose::preset("stand").unwrap();
        let rest = b.pose(&pose).unwrap();
        pose.breath_l = 0.6;
        let full = b.pose(&pose).unwrap();
        for side in [Side::Left, Side::Right] {
            let up = 1000. * (full.heads()[side.arm()][2] - rest.heads()[side.arm()][2]);
            assert!((1.0..4.).contains(&up), "shoulder {up} mm");
        }
    }

    #[test]
    fn feet_stay_and_the_weight_goes_where_it_should() {
        for text in PEOPLE {
            let b = body(text);
            let rest = b.pose(&Pose::preset("stand").unwrap()).unwrap();
            let sole: Vec<usize> = (0..b.vertices().len())
                .filter(|&i| b.vertices()[i][2] < 0.02)
                .step_by(40)
                .collect();
            for name in ["stand", "wait"] {
                let clip = Clip::preset(name, 30.).unwrap();
                let mut sides = [0_f64; 2];
                for i in 0..60 {
                    let pose = clip.pose_at(&b, 0.5 * f64::from(i)).unwrap();
                    let frame = b.pose(&pose).unwrap();
                    for &v in &sole {
                        let moved = dist(b.skin_point(&frame, v), b.skin_point(&rest, v));
                        assert!(moved < 1e-4, "{text} {name} {i}: {moved}");
                    }
                    let weight = b.stance().unwrap().weight(&b, &pose).unwrap();
                    let half = 0.5 * (rest.heads()[6][0] - rest.heads()[26][0]);
                    let share = weight[0] / half;
                    sides = [sides[0].min(share), sides[1].max(share)];
                    // The hip above the free leg drops, and that knee gives way.
                    if share > 0.5 {
                        assert!(pose.angle("pelvis_list") < -2.);
                        assert!(pose.angle("right.knee") > pose.angle("left.knee") + 3.);
                    }
                }
                if name == "wait" {
                    assert!(sides[0] < -0.5 && sides[1] > 0.5, "{text}: {sides:?}");
                    assert!(sides[0] > -0.95 && sides[1] < 0.95, "{text}: {sides:?}");
                } else {
                    assert!(sides[0] > -0.1 && sides[1] < 0.1, "{text}: {sides:?}");
                }
            }
        }
    }

    #[test]
    fn a_stand_needs_its_feet_and_enough_time() {
        assert_eq!(Clip::preset("wait", 5.).unwrap_err().code, "invalid_clip");
        assert!(Clip::preset("stand", 5.).is_ok());
        let mut clip = Clip::preset("stand", 5.).unwrap();
        for key in &mut clip.keys {
            key.pose.support = Support::Free;
        }
        assert_eq!(clip.validate().unwrap_err().code, "invalid_clip");
        let text = serde_json::to_string(&Clip::preset("wait", 30.).unwrap()).unwrap();
        let back: Clip = serde_json::from_str(&text).unwrap();
        assert_eq!(back.alive, Some(Alive::new(1, true)));
    }
}
