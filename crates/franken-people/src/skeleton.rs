//! Bones and their joints in a fitted body.
//!
//! The skin widens with weight, but the skeleton hardly does. Bones therefore take their
//! breadth from a second fit: the same height, sex, age and frame at a usual weight. At the
//! knee, ankle, neck and arm the joint stays in the middle of the actual limb, and the bone
//! between two joints leans to meet both.
use crate::{
    Joint, Person, Point, Result, Sex,
    basis::{Basis, Region},
    math::{add, mix, mul, sub},
    shape::{Shape, smooth},
};

/// CDC 2000 median body mass index at 2, 4, ... 20 years, boys then girls. The last value is
/// for grown adults, chosen where the pelvis has the breadth measured in CT studies.
const USUAL_BMI: [[f64; 11]; 2] = [
    [
        16.55, 15.63, 15.38, 15.78, 16.65, 17.81, 19.16, 20.56, 21.90, 23.02, 24.60,
    ],
    [
        16.39, 15.30, 15.22, 15.83, 16.86, 18.10, 19.35, 20.45, 21.28, 21.72, 22.00,
    ],
];
const GROWN: f64 = 28.;
/// How much of the skin's change in breadth the bones share.
#[derive(Clone, Copy)]
struct Give {
    /// Share of the rib cage, and the heights between which it grows from none at the hips.
    ribs: f64,
    rise: [f64; 2],
    /// Share of the sit bones, below the hip joint.
    seat: f64,
    /// Share of the outer end of the thigh bone. The joint itself does not follow.
    hip: f64,
    leg: f64,
}
impl Give {
    /// Part of the way to another rule, so that no bone jumps at one exact weight.
    fn toward(self, b: Self, t: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * t;
        Self {
            ribs: mix(self.ribs, b.ribs),
            rise: [0, 1].map(|i| mix(self.rise[i], b.rise[i])),
            seat: mix(self.seat, b.seat),
            hip: mix(self.hip, b.hip),
            leg: mix(self.leg, b.leg),
        }
    }
}
/// A thin person has little between bone and skin.
const THIN: Give = Give {
    ribs: 0.85,
    rise: [0.94, 1.06],
    seat: 0.25,
    hip: 0.5,
    leg: 0.5,
};
/// Rib cages do widen with weight, by about 0.4 of what the skin over them does. Legs do not.
const HEAVY: Give = Give {
    ribs: 0.4,
    rise: [1.02, 1.18],
    seat: 0.,
    hip: 0.,
    leg: 0.,
};
/// The skin puts a woman's hip joints 187 mm apart at 165 cm. Twice the distance to the midline
/// on radiographs is 176 mm for women and 181 for men (Bardakos and Freeman, letter in Bone &
/// Joint 360, 2012, 1(2)).
const FEMALE_HIPS: f64 = 0.95;

/// Mass at the usual body mass index, in kg.
pub(crate) fn usual_mass(person: &Person) -> f64 {
    let row = &USUAL_BMI[usize::from(person.request.sex == Sex::Female)];
    let age = person.request.age_years;
    let at = if age < 20. {
        (age - 2.) / 2.
    } else {
        9. + ((age - 20.) / (GROWN - 20.)).min(1.)
    };
    let i = (at as usize).min(9);
    let bmi = row[i] + (row[i + 1] - row[i]) * (at - i as f64);
    bmi * person.height_m * person.height_m
}

#[derive(Clone)]
pub(crate) struct Skeleton {
    own: Shape,
    /// At a usual weight, without the slimmer flanks that soft tissue gives.
    usual: Shape,
    /// Heights of the hip, knee and ankle on the reference form.
    leg: [f64; 3],
    /// How closely muscle follows the skin. Fat lies outside muscle, so a heavy person has the
    /// usual muscles unless they are trained. In a thin person there is no room for the usual ones.
    follow: f64,
    give: Give,
    female: f64,
    /// How far the knee and ankle lie from where the usual body has them, left then right.
    lean: [[Point; 2]; 2],
}

/// At ordinary weight the fitted skeleton is independent of the trial
/// girth. Reuse the two reference fits across the mass correction.
pub(crate) struct Reference {
    frame: Shape,
    transverse: f64,
    female: f64,
}

impl Reference {
    pub(crate) fn new(own: Shape, person: &Person, basis: &'static Basis) -> Result<Self> {
        let kg = usual_mass(person);
        let usual = own.at_mass(person, kg, basis)?;
        let r = &person.request;
        Ok(Self {
            frame: usual.frame(kg, basis)?,
            transverse: usual.transverse,
            female: f64::from(r.sex == Sex::Female) * smooth(r.age_years, 7., 18.),
        })
    }

    pub(crate) fn fit(&self, own: Shape, basis: &Basis) -> Skeleton {
        let weight = own.transverse / self.transverse;
        let mut out = Skeleton {
            own,
            usual: self.frame,
            follow: (own.developed).max(smooth(weight, 1.15, 1.)),
            give: HEAVY.toward(THIN, smooth(weight, 1., 0.93)),
            female: self.female,
            leg: [2, 4, 6].map(|j| basis.joints[j].head_m[2]),
            lean: [[[0.; 3]; 2]; 2],
        };
        out.lean = [2, 22].map(|hip| {
            [hip + 2, hip + 4].map(|j| {
                let p = basis.joints[j].head_m;
                sub(own.map(Region::Leg, p), out.average(Region::Leg, p))
            })
        });
        out
    }
}

impl Skeleton {
    /// Bind the arm anchors and the final rig by the same placement rule.
    pub(crate) fn joints(&self, basis: &Basis) -> Vec<Joint> {
        let mut joints: Vec<Joint> = basis
            .joints
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let reg = Region::joint(i);
                // The collarbone ends in the shoulder, which moves with the skin.
                let place = |p| match i {
                    48 | 74 => self.own.map(reg, p),
                    _ => self.place(reg, p),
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
        joints
    }

    fn average(&self, region: Region, p: Point) -> Point {
        let mut out = self.usual.map(region, p);
        out[0] *= 1. - (1. - FEMALE_HIPS) * self.female * smooth(p[2], 1.16, 1.04);
        out
    }

    /// Where a point of the reference skeleton lies in the fitted body.
    pub(crate) fn place(&self, region: Region, p: Point) -> Point {
        let own = self.own.map(region, p);
        let [x, _, z] = p;
        let Give {
            ribs,
            rise: [low, high],
            seat,
            hip: outer_hip,
            leg,
        } = self.give;
        let (shift, share) = match region {
            Region::Body => (
                [0.; 3],
                seat * smooth(z, 0.90, 0.87)
                    + ribs * smooth(z, low, high)
                    + (1. - ribs) * smooth(z, 1.40, 1.50),
            ),
            Region::Leg => {
                let [hip, knee, ankle] = self.leg;
                let [k, a] = self.lean[usize::from(x < 0.)];
                let thigh = ((hip - z) / (hip - knee)).clamp(0., 1.);
                let shin = ((knee - z) / (knee - ankle)).clamp(0., 1.);
                let outer = smooth(x.abs(), 0.100, 0.130);
                let share = (leg * smooth(z, 0.95, 0.85)).max(outer_hip * outer);
                (
                    mix(mul(k, thigh), a, shin),
                    share + (1. - share) * smooth(z, 0.25, 0.09),
                )
            }
            _ => return own,
        };
        mix(add(self.average(region, p), shift), own, share)
    }

    /// Where a point in the belly of a muscle lies.
    pub(crate) fn flesh(&self, region: Region, p: Point) -> Point {
        mix(self.place(region, p), self.own.map(region, p), self.follow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Body, Pose,
        atlas::{Atlas, Registration},
        parse,
    };

    const PACK: &[u8] = include_bytes!("../../../assets/anatomy.fpsolid");

    fn body(desc: &str) -> Body {
        Body::fit(&parse(desc).unwrap()).unwrap()
    }

    /// Following the skin, the hips of these men were 151 to 223 mm apart.
    #[test]
    fn weight_moves_the_skin_and_not_the_hips() {
        for (who, weights) in [
            ("28y man 178cm", [58, 78, 130]),
            ("26y woman 165cm", [45, 60, 100]),
            ("8y boy 128cm", [20, 26, 40]),
        ] {
            let bodies = weights.map(|kg| body(&format!("{who} {kg}kg")));
            let apart = |b: &Body, joint: usize| 2. * b.joints[joint].head_m[0];
            let [thin, usual, heavy] = &bodies;
            for other in [thin, heavy] {
                assert!((apart(usual, 2) - apart(other, 2)).abs() < 0.001, "{who}");
            }
            // The knees stay in the middle of the leg, which does move out.
            assert!(apart(heavy, 4) > apart(usual, 4) + 0.02, "{who}");
            for b in &bodies {
                for (joint, region) in [(4, Region::Leg), (24, Region::Leg), (6, Region::Foot)] {
                    let p = b.basis.joints[joint].head_m;
                    let off = sub(b.joints[joint].head_m, b.shape.map(region, p));
                    assert!(off.iter().all(|v| v.abs() < 1e-9), "{who} {joint}");
                }
            }
        }
    }

    /// Bones keep their breadth, so they come through first in people who are thin or lean.
    #[test]
    fn bones_stay_inside_thin_and_heavy_people() {
        let atlas = Atlas::open(PACK).unwrap();
        let check = |desc: &str| {
            let b = body(desc);
            let fit = Registration::new(&b);
            for pose in ["stand", "seated", "squat"] {
                let frame = b.pose(&Pose::preset(pose).unwrap()).unwrap();
                let skin = b.collider(&frame).unwrap();
                for e in atlas.elements().iter().filter(|e| e.layer == "bone") {
                    let points = fit.bind(e, &atlas.mesh(&e.id).unwrap());
                    // Only a few points of these reach the skin, so none may be skipped.
                    let budget = match e.id.trim_end_matches(['L', 'R']) {
                        "FEMUR_" | "HIP_BONE_" | "SCAPULA_" | "CLAVICLE_" => points.len(),
                        _ => 600,
                    };
                    let c = skin
                        .containment(&fit.pose(&points, &frame).unwrap(), budget)
                        .unwrap();
                    assert!(c.largest_escape_m < 0.001, "{desc} {pose} {} {c:?}", e.id);
                }
            }
        };
        std::thread::scope(|s| {
            for desc in [
                "28y man 178cm 58kg",
                "28y man 178cm 58kg 7% body fat",
                "28y man 160cm 45kg 7% body fat",
                "28y woman 188cm 55kg 18% body fat",
                "25y woman 175cm 48kg 14% body fat",
                "8y boy 128cm 20kg",
                "3y girl 95cm 11kg",
                "28y man 178cm 78kg 8% body fat",
                "26y woman 165cm 60kg 15% body fat",
                "28y man 178cm 100kg 10% body fat",
                "28y man 178cm 130kg",
                "26y woman 165cm 100kg",
            ] {
                s.spawn(move || check(desc));
            }
        });
    }

    #[test]
    fn the_shoulder_girdle_stays_covered_in_a_forward_reach() {
        let atlas = Atlas::open(PACK).unwrap();
        // Thin cover on the adult clavicle, a broad shoulder on the
        // heavier build and a proportionally large blade during growth.
        for desc in [
            "28y man 178cm 78kg 8% body fat",
            "28y man 178cm 130kg",
            "3y girl 95cm 11kg",
        ] {
            let b = body(desc);
            let fit = Registration::new(&b);
            let bones = [
                "CLAVICLE_L",
                "CLAVICLE_R",
                "SCAPULA_L",
                "SCAPULA_R",
                "HUMERUS_L",
                "HUMERUS_R",
            ]
            .map(|id| {
                let bone = atlas.elements().iter().find(|e| e.id == id).unwrap();
                (id, fit.bind(bone, &atlas.mesh(id).unwrap()))
            });
            for lift in [90., 110., 135., 150.] {
                let mut pose = Pose::preset("stand").unwrap();
                for side in ["left", "right"] {
                    for (name, angle) in [
                        ("shoulder", lift),
                        ("abduct", 8.),
                        ("elbow", 8.),
                        ("pronate", 78.),
                    ] {
                        pose.set(&format!("{side}.{name}"), angle).unwrap();
                    }
                }
                let frame = b.pose(&pose).unwrap();
                let skin = b.collider(&frame).unwrap();
                for (id, bone) in &bones {
                    let points = fit.pose(bone, &frame).unwrap();
                    let c = skin.containment(&points, points.len()).unwrap();
                    assert_eq!(c.tested, points.len());
                    assert_eq!(c.ambiguous, 0);
                    assert_eq!(c.outside, 0, "{desc} {lift} {id} {c:?}");
                }
            }
        }
    }

    #[test]
    fn ribs_stay_inside_a_breath() {
        let atlas = Atlas::open(PACK).unwrap();
        let check = |desc: &str| -> Vec<String> {
            let mut out = Vec::new();
            let b = body(desc);
            let fit = Registration::new(&b);
            // A quiet breath, and a very deep one. The skin only enlarges its quiet breath, so in the
            // deep one bones come through by up to 4.7 mm in very thin people and in children. That
            // is a known fault, and it must not grow.
            let quiet = b.quiet_breath_l();
            for (litres, most) in [(quiet, 0.001), ((6. * quiet).min(3.), 0.005)] {
                let mut pose = Pose::preset("stand").unwrap();
                pose.breath_l = litres;
                let frame = b.pose(&pose).unwrap();
                let skin = b.collider(&frame).unwrap();
                for e in atlas.elements().iter().filter(|e| {
                    ["RIB_", "CARTILAGE_", "STERNUM", "CLAVICLE_"]
                        .iter()
                        .any(|name| e.id.starts_with(name))
                }) {
                    let points = fit.bind(e, &atlas.mesh(&e.id).unwrap());
                    let c = skin
                        .containment(&fit.pose(&points, &frame).unwrap(), 600)
                        .unwrap();
                    if c.largest_escape_m >= most {
                        let mm = 1000. * c.largest_escape_m;
                        out.push(format!("{desc} {litres:.2} l {} {mm:.2} mm", e.id));
                    }
                }
            }
            out
        };
        let people = [
            "28y man 178cm 78kg",
            "28y man 160cm 45kg 7% body fat",
            "25y woman 175cm 48kg 14% body fat",
            "26y woman 165cm 60kg",
            "8y boy 128cm 26kg",
            "28y man 178cm 130kg",
        ];
        let out: Vec<String> = std::thread::scope(|s| {
            let all = people.map(|desc| s.spawn(move || check(desc)));
            all.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        assert!(out.is_empty(), "{out:#?}");
    }
}
