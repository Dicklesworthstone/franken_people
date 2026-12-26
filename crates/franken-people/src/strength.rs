//! The greatest torque of a joint at full effort, against its angle, its speed, and the age, sex
//! and size of a person. Every number follows from a published test of living people, and says
//! what had to be assumed beyond it. Ages that nobody tested are refused.
mod table;
#[cfg(test)]
mod tests;

use crate::{Error, GRAVITY_M_S2, Person, Result, Sex};
use serde::Serialize;
pub use table::SOURCES;
use table::{CHILDREN, Curve, ELBOW_EXTENSION, ELBOW_FLEXION, Grid, LEGS, WRIST};

/// Angles and speeds of `frey_law_2012`, in degrees and degrees per second.
const ELBOW_DEG: [f64; 5] = [15., 40., 65., 90., 110.];
const ELBOW_SPEEDS: [f64; 6] = [0., 60., 120., 180., 240., 300.];
/// Mean height times mass of its men and women, in kg m.
const ELBOW_KG_M: [f64; 2] = [1.801 * 81.5, 1.661 * 67.3];
/// Speed of `peleg_2025`.
const WRIST_SPEED: f64 = 90.;
/// `graves_1990`: mean and deviation in N m with the back upright and bent by 72 degrees, for men
/// and women. The means between lie on a line.
const TRUNK: [[[f64; 2]; 2]; 2] = [
    [[235.8, 85.2], [464.9, 150.7]],
    [[134.6, 53.2], [237.3, 71.9]],
];
const TRUNK_DEG: f64 = 72.;
/// `baillargeon_2024`: torque per kilogram at the mean age of 48, change per year, deviation.
const SHOULDER: [f64; 3] = [0.40, -0.0033, 0.12];

/// One way to turn a joint. Angles have the signs of the pose controls: bending the hip, knee,
/// back and elbow, lifting the foot and bending the palm count up from zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    HipExtension,
    HipFlexion,
    HipAbduction,
    KneeExtension,
    KneeFlexion,
    AnklePlantarflexion,
    AnkleDorsiflexion,
    TrunkExtension,
    /// Mean over all directions, with the arm raised sideways by 90 degrees.
    ShoulderAnyDirection,
    ShoulderAbduction,
    ShoulderExternalRotation,
    ElbowFlexion,
    ElbowExtension,
    WristFlexion,
    WristExtension,
    WristUlnarDeviation,
    WristRadialDeviation,
}
use Action::*;

/// What a number assumes beyond the tests it comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Assumption {
    /// On a straight line between younger and older people. Nobody of this age was tested.
    BetweenAgeGroups,
    /// The paper's formula, or its last value, outside the angles that were tested.
    BeyondTestedAngles,
    /// Faster movement by the paper's formula, or the value at the nearest speed that was tested.
    BeyondTestedSpeeds,
    /// On a line between the two speeds that were tested, one shortening and one lengthening.
    BetweenTestedSpeeds,
    /// Children were tested in one posture. The rest follows the curve of young adults.
    CurveOfYoungAdults,
    /// Tested in one posture and used for all of them.
    OnePosture,
    /// The paper gives the peak over the whole movement, not its angle.
    PeakOfTheMovement,
    /// Men and women were averaged together.
    BothSexesTogether,
    /// The paper does not say how large its people were, so this does not follow size.
    NotScaledToSize,
    /// Fewer than half of the people tested could move this fast here. The torque is set to zero.
    FewMoveThisFast,
}
use Assumption::*;

#[derive(Clone, Debug, Serialize)]
pub struct Torque {
    pub action: Action,
    pub angle_deg: f64,
    /// Positive while the acting muscles shorten, negative while they are stretched.
    pub speed_deg_s: f64,
    pub torque_nm: f64,
    /// Standard deviation between people of one group.
    pub sd_nm: f64,
    pub source: &'static str,
    pub assumes: Vec<Assumption>,
}

/// Where and in whom an action was tested.
#[derive(Clone, Debug, Serialize)]
pub struct Tested {
    pub ages: [f64; 2],
    pub angles_deg: [f64; 2],
    pub speeds_deg_s: [f64; 2],
    pub source: &'static str,
}

impl Action {
    pub const ALL: [Self; 17] = [
        HipExtension,
        HipFlexion,
        HipAbduction,
        KneeExtension,
        KneeFlexion,
        AnklePlantarflexion,
        AnkleDorsiflexion,
        TrunkExtension,
        ShoulderAnyDirection,
        ShoulderAbduction,
        ShoulderExternalRotation,
        ElbowFlexion,
        ElbowExtension,
        WristFlexion,
        WristExtension,
        WristUlnarDeviation,
        WristRadialDeviation,
    ];

    pub fn name(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default()
    }

    pub fn named(text: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|a| a.name() == text)
            .ok_or_else(|| {
                Error::new(
                    "unknown_action",
                    format!("There is no strength test called {text:?}"),
                    format!("Use one of {}.", Self::ALL.map(Self::name).join(", ")),
                )
            })
    }

    /// Row of the leg curves.
    fn leg(self) -> Option<usize> {
        [
            HipExtension,
            HipFlexion,
            KneeExtension,
            KneeFlexion,
            AnklePlantarflexion,
            AnkleDorsiflexion,
        ]
        .iter()
        .position(|&a| a == self)
    }

    /// Row of the children's table, and the angle at which they were tested.
    fn child(self) -> Option<(usize, f64)> {
        Some(match self {
            HipExtension => (0, 90.),
            HipFlexion => (1, 90.),
            HipAbduction => (2, 0.),
            KneeExtension => (3, 90.),
            KneeFlexion => (4, 90.),
            AnkleDorsiflexion => (5, 0.),
            ShoulderAbduction => (6, 0.),
            ShoulderExternalRotation => (7, 0.),
            ElbowFlexion => (8, 90.),
            ElbowExtension => (9, 90.),
            _ => return None,
        })
    }

    /// The tests behind this action, youngest people first.
    pub fn tested(self) -> Vec<Tested> {
        let mut all = Vec::new();
        if let Some((_, at)) = self.child() {
            all.push(Tested {
                ages: [4., 18.],
                angles_deg: [at; 2],
                speeds_deg_s: [0.; 2],
                source: "hebert_2015",
            });
        }
        let (ages, angles_deg, speeds_deg_s, source) = match self {
            HipExtension | HipFlexion => ([18., 76.], [-29., 74.], [-60., 120.], "anderson_2007"),
            KneeExtension | KneeFlexion => ([18., 76.], [0., 103.], [-75., 150.], "anderson_2007"),
            AnklePlantarflexion | AnkleDorsiflexion => {
                ([18., 76.], [-34., 29.], [-60., 120.], "anderson_2007")
            }
            TrunkExtension => ([18., 45.], [0., TRUNK_DEG], [0.; 2], "graves_1990"),
            ShoulderAnyDirection => ([19., 87.], [90.; 2], [0.; 2], "baillargeon_2024"),
            ElbowFlexion | ElbowExtension => ([18., 36.], [15., 110.], [0., 300.], "frey_law_2012"),
            WristFlexion | WristExtension => (
                [18., 36.],
                [-5., 40.],
                [-WRIST_SPEED, WRIST_SPEED],
                "peleg_2025",
            ),
            // Ulnar deviation is negative in a pose.
            WristUlnarDeviation | WristRadialDeviation => (
                [18., 36.],
                [-40., 5.],
                [-WRIST_SPEED, WRIST_SPEED],
                "peleg_2025",
            ),
            HipAbduction | ShoulderAbduction | ShoulderExternalRotation => return all,
        };
        all.push(Tested {
            ages,
            angles_deg,
            speeds_deg_s,
            source,
        });
        all
    }
}

/// Greatest torque of one action of a person, or a refusal where nobody of this age was tested.
pub fn torque(person: &Person, action: Action, angle_deg: f64, speed_deg_s: f64) -> Result<Torque> {
    crate::bounded("angle_deg", angle_deg, -180., 180.)?;
    crate::bounded("speed_deg_s", speed_deg_s, -2000., 2000.)?;
    let age = person.request.age_years;
    let tests = action.tested();
    let Some(test) = tests.iter().find(|t| age >= t.ages[0] && age < t.ages[1]) else {
        let ages: Vec<_> = tests
            .iter()
            .map(|t| format!("{} to {}", t.ages[0], t.ages[1] - 1.))
            .collect();
        return Err(Error::new(
            "outside_model",
            format!(
                "No strength test of {} covers age {age}",
                action.name().replace('_', " ")
            ),
            format!("Tested ages are {}.", ages.join(" and ")),
        ));
    };
    let mut out = Torque {
        action,
        angle_deg,
        speed_deg_s,
        torque_nm: 0.,
        sd_nm: 0.,
        source: test.source,
        assumes: Vec::new(),
    };
    let speed = speed_deg_s.clamp(test.speeds_deg_s[0], test.speeds_deg_s[1]);
    if speed != speed_deg_s && test.source != "hebert_2015" {
        out.assumes.push(BeyondTestedSpeeds);
    }
    let angle = angle_deg.clamp(test.angles_deg[0], test.angles_deg[1]);
    if angle != angle_deg && !matches!(test.source, "hebert_2015" | "baillargeon_2024") {
        out.assumes.push(BeyondTestedAngles);
    }
    let kg = person.request.mass_kg;
    let sex = usize::from(person.request.sex == Sex::Female);
    let [mean, sd] = match test.source {
        "anderson_2007" => {
            let row = action.leg().expect("the legs have curves");
            let groups = LEGS.iter().filter(|g| g.sex == person.request.sex);
            let known: Vec<_> = groups
                .map(|g| (g.age, g.curves[row].at(angle_deg, speed.max(speed_deg_s))))
                .collect();
            if (26. ..55.).contains(&age) {
                out.assumes.push(BetweenAgeGroups);
            }
            along(&known, age).map(|v| v * kg * GRAVITY_M_S2 * person.height_m)
        }
        "frey_law_2012" => {
            let [mean, sd] = elbow(action, sex, angle, speed);
            if mean == 0. {
                out.assumes.push(FewMoveThisFast);
            }
            [mean, sd].map(|v| v * kg * person.height_m / ELBOW_KG_M[sex])
        }
        "peleg_2025" => {
            let way = match action {
                WristFlexion => 0,
                WristExtension => 1,
                WristUlnarDeviation => 2,
                _ => 3,
            };
            let [shorter, longer] = WRIST[sex][way];
            let t = 0.5 - 0.5 * speed / WRIST_SPEED;
            out.assumes.push(PeakOfTheMovement);
            if speed.abs() < WRIST_SPEED {
                out.assumes.push(BetweenTestedSpeeds);
            }
            [0, 1].map(|i| kg * (shorter[i] + t * (longer[i] - shorter[i])))
        }
        "graves_1990" => {
            let [upright, bent] = TRUNK[sex];
            out.assumes.push(NotScaledToSize);
            [0, 1].map(|i| upright[i] + angle / TRUNK_DEG * (bent[i] - upright[i]))
        }
        "baillargeon_2024" => {
            let [at_48, a_year, sd] = SHOULDER;
            out.assumes.push(BothSexesTogether);
            if angle_deg != angle {
                out.assumes.push(OnePosture);
            }
            [at_48 + a_year * (age - 48.), sd].map(|v| v * kg)
        }
        _ => {
            let (row, at) = action.child().expect("children were tested");
            // A row holds girls first. An age in years stands for the middle of that year.
            let known: Vec<_> = (4..18)
                .zip(CHILDREN[row][1 - sex])
                .map(|(year, v)| (f64::from(year) + 0.5, v))
                .collect();
            let still = along(&known, age).map(|v| v * kg);
            // Share of the tested value that young adults keep at this angle and speed.
            let young = |a: f64, v: f64| match action {
                ElbowFlexion | ElbowExtension => Some(elbow(action, sex, a, v.max(0.))[0]),
                _ => Some(LEGS[sex].curves[action.leg()?].at(a, v)[0]),
            };
            let same = angle_deg == at && speed_deg_s == 0.;
            let adults = tests.last().filter(|t| t.source != test.source);
            let within = |[low, high]: [f64; 2], v: f64| (low..=high).contains(&v);
            let speeds = adults.map_or([0.; 2], |t| t.speeds_deg_s);
            if !within(speeds, speed_deg_s) {
                out.assumes.push(BeyondTestedSpeeds);
            }
            // The curve starts from the angle at which the children were tested.
            if !same
                && adults.is_some_and(|t| ![at, angle_deg].iter().all(|&a| within(t.angles_deg, a)))
            {
                out.assumes.push(BeyondTestedAngles);
            }
            let share = match young(angle_deg, speed_deg_s.max(speeds[0])) {
                _ if same => 1.,
                Some(here) => {
                    out.assumes.push(CurveOfYoungAdults);
                    if here == 0. && matches!(action, ElbowFlexion | ElbowExtension) {
                        out.assumes.push(FewMoveThisFast);
                    }
                    here / young(at, 0.).unwrap_or(1.)
                }
                None => {
                    if angle_deg != at {
                        out.assumes.push(OnePosture);
                    }
                    1.
                }
            };
            still.map(|v| v * share)
        }
    };
    (out.torque_nm, out.sd_nm) = (mean, sd);
    Ok(out)
}

/// The greatest torque at one speed over the angles that were tested, by whole degrees.
pub fn strongest(person: &Person, action: Action, speed_deg_s: f64) -> Result<Torque> {
    let age = person.request.age_years;
    let [from, to] = action
        .tested()
        .into_iter()
        .find(|t| age >= t.ages[0] && age < t.ages[1])
        .map_or([0.; 2], |t| t.angles_deg);
    let mut best = torque(person, action, from, speed_deg_s)?;
    for step in 1..=(to - from) as u32 {
        let next = torque(person, action, from + f64::from(step), speed_deg_s)?;
        if next.torque_nm > best.torque_nm {
            best = next;
        }
    }
    Ok(best)
}

impl Curve {
    /// Share of weight times height that the torque reaches, and its deviation.
    fn at(&self, angle_deg: f64, speed_deg_s: f64) -> [f64; 2] {
        let [width, best, slow, fast, growth] = self.shape;
        let by_angle = (width * (angle_deg.to_radians() - best)).cos().max(0.);
        let speed = speed_deg_s.to_radians();
        let w = speed.abs();
        let by_speed = (2. * slow * fast + w * (fast - 3. * slow))
            / (2. * slow * fast + w * (2. * fast - 4. * slow));
        let stretched = 1. + growth * (-speed).max(0.);
        let share = by_angle * by_speed.max(0.) * stretched;
        [self.size * share, self.sd * share]
    }
}

/// Mean and deviation at `x` on straight lines between known places, constant beyond them.
fn along(known: &[(f64, [f64; 2])], x: f64) -> [f64; 2] {
    let k = known.partition_point(|p| p.0 <= x);
    if k == 0 || k == known.len() {
        return known[k.min(known.len() - 1)].1;
    }
    let ((x0, a), (x1, b)) = (known[k - 1], known[k]);
    let t = (x - x0) / (x1 - x0);
    // A missing neighbour is not a number and must not spoil the known place itself.
    if t == 0. {
        return a;
    }
    [0, 1].map(|i| a[i] + t * (b[i] - a[i]))
}

/// The elbow of the people tested, in N m. Zero where fewer than half of them reached the speed.
fn elbow(action: Action, sex: usize, angle_deg: f64, speed_deg_s: f64) -> [f64; 2] {
    let grid: &Grid = if action == ElbowFlexion {
        &ELBOW_FLEXION[sex]
    } else {
        &ELBOW_EXTENSION[sex]
    };
    let rows: Vec<_> = ELBOW_SPEEDS
        .into_iter()
        .zip(grid)
        .map(|(v, row)| {
            let known: Vec<_> = ELBOW_DEG
                .into_iter()
                .zip(row)
                .map(|(a, cell)| (a, cell.unwrap_or([f64::NAN; 2])))
                .collect();
            (v, along(&known, angle_deg))
        })
        .collect();
    let out = along(&rows, speed_deg_s);
    if out[0].is_nan() { [0.; 2] } else { out }
}
