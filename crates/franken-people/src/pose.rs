//! A bounded, sparse pose language. Every angle is in degrees, every translation in metres.
use crate::{Error, Point, Result, bounded, expression, hand};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Support {
    #[default]
    Both,
    /// Symmetric turned-out feet. The knee drives coupled hip and ankle flexion.
    Turnout,
    Left,
    Right,
    Free,
}

/// A deep breath of a tall adult. The shape of the trunk was only compared with quiet ones.
const MAX_BREATH_L: f64 = 3.;

/// Tone of an awake face at rest, on both sides where an action has sides. We chose it by eye on
/// photographs of a man and a woman in portrait light. With every action at zero the eyes stare,
/// white below the iris, and the corners of the mouth sulk. The lower lids here meet the lower edge
/// of the iris, the corners lift a little and the lips part a little: calm and awake, not yet a
/// smile. The inner brow raised looks sad. The upper lid gets no `lid_close`: even 0.07 brought its
/// margin to 2.7 to 2.9 mm over the corneal apex, as low as in people in their fifties
/// (docs/references.md, height of the upper lid). There is no published value for the rest.
pub(crate) const RESTING_FACE: [(&str, f64); 5] = [
    ("corner_pull", 0.13),
    ("cheek_raise", 0.12),
    ("lid_tighten", 0.12),
    ("lips_part", 0.1),
    ("brow_raise_outer", 0.12),
];

#[derive(Debug, Clone, Serialize)]
pub struct Control {
    pub name: String,
    pub min_deg: f64,
    pub max_deg: f64,
    pub positive: &'static str,
}

/// Conservative authoring policy. Population averages do not define personal stops.
pub fn controls() -> &'static [Control] {
    static TABLE: OnceLock<Vec<Control>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut items = Vec::new();
        let mut add = |name: String, min_deg: f64, max_deg: f64, positive: &'static str| {
            items.push(Control {
                name,
                min_deg,
                max_deg,
                positive,
            });
        };
        for (name, min, max, direction) in [
            ("pelvis", -20., 35., "tilt the pelvis forward"),
            ("pelvis_list", -20., 20., "lower the left hip"),
            ("pelvis_turn", -30., 30., "turn the pelvis left"),
            ("spine", -28., 65., "forward flexion"),
            ("twist", -50., 50., "turn left"),
            ("lean", -35., 35., "lean left"),
            ("neck", -50., 55., "look down"),
            ("gaze", -75., 75., "turn head left"),
            ("jaw", 0., 32., "open jaw"),
            ("eyes", -28., 28., "look left"),
            ("eyes_up", -25., 25., "look up"),
            ("converge", -3., 25., "turn each eye to the nose"),
        ] {
            add(name.to_string(), min, max, direction);
        }
        for side in ["left", "right"] {
            for (name, min, max, direction) in [
                ("hip", -20., 120., "lift thigh forward"),
                ("hip_out", -15., 45., "abduct thigh"),
                ("turnout", -25., 50., "external rotation"),
                ("knee", 0., 130., "bend knee"),
                ("ankle", -45., 30., "dorsiflex"),
                ("invert", -15., 30., "turn sole inward"),
                ("toes", -15., 55., "extend toes"),
                ("shoulder", -40., 170., "raise arm forward"),
                ("abduct", -12., 165., "raise arm laterally"),
                ("arm_twist", -65., 80., "external rotation"),
                (
                    "elbow",
                    0.,
                    crate::flexion::ELBOW_MAX_DEG,
                    "bend elbow within fitted forearm contact limit",
                ),
                ("pronate", -75., 80., "turn palm down"),
                ("wrist", -65., 65., "palmar flexion"),
                ("deviation", -25., 15., "radial deviation"),
                (
                    "thumb_across",
                    hand::ACROSS[0],
                    hand::ACROSS[1],
                    "sweep thumb across palm",
                ),
                (
                    "thumb_lift",
                    hand::LIFT[0],
                    hand::LIFT[1],
                    "raise thumb off palm",
                ),
                ("thumb", 0., 80., "curl thumb"),
                ("index", 0., 90., "curl index"),
                ("middle", 0., 90., "curl middle"),
                ("ring", 0., 90., "curl ring"),
                ("little", 0., 90., "curl little"),
            ] {
                add(format!("{side}.{name}"), min, max, direction);
            }
            for (joint, low, high) in [("mcp", -8., 60.), ("ip", -10., 80.)] {
                add(
                    format!("{side}.thumb.{joint}"),
                    low,
                    high,
                    "override individual phalanx flexion",
                );
            }
            for finger in ["index", "middle", "ring", "little"] {
                for (joint, high) in [("mcp", 85.), ("pip", 95.), ("dip", 65.)] {
                    add(
                        format!("{side}.{finger}.{joint}"),
                        0.,
                        high,
                        "override individual phalanx flexion",
                    );
                }
            }
        }
        items
    })
}

/// Unspecified channels are zero. The zero pose has lowered arms and a straight elbow.
/// The original mesh bind posture is available separately as Body::bind_frame.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pose {
    pub angles_deg: BTreeMap<String, f64>,
    pub support: Support,
    pub translation_m: Point,
    /// Turn of the whole body about its root joint, as a unit quaternion. This lays a person
    /// down. It needs free support, because planted feet already place the body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation_xyzw: Option<[f64; 4]>,
    /// Strength of each facial action from 0 to 1. Only the detailed head shows them.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub expression: BTreeMap<String, f64>,
    /// Air in the lungs above the resting level, in litres. It widens the trunk by as much.
    #[serde(skip_serializing_if = "at_rest")]
    pub breath_l: f64,
}

fn at_rest(litres: &f64) -> bool {
    *litres == 0.
}

impl Pose {
    pub fn angle(&self, key: &str) -> f64 {
        self.angles_deg.get(key).copied().unwrap_or(0.)
    }

    /// Sparse finger overrides inherit the whole finger's curl. Resolve this
    /// at each key before interpolation, including the limiting pose at a key.
    pub(crate) fn effective_angle(&self, key: &str) -> f64 {
        if let Some(&value) = self.angles_deg.get(key) {
            return value;
        }
        match key.rsplit_once('.') {
            Some((thumb, "mcp")) if thumb.ends_with("thumb") => self.angle(thumb) * 0.75,
            Some((finger, "mcp")) => self.angle(finger) * 0.8,
            Some((finger, "pip" | "ip")) => self.angle(finger),
            Some((finger, "dip")) => self.angle(finger) * 0.65,
            // Every other control stands for itself.
            _ => 0.,
        }
    }

    pub fn set(&mut self, key: &str, angle: f64) -> Result<()> {
        let limit = controls()
            .iter()
            .find(|x| x.name == key)
            .ok_or_else(|| unknown(key))?;
        validate_angle(limit, angle)?;
        self.angles_deg.insert(key.to_string(), angle);
        Ok(())
    }

    /// Set an angle, held at the limits of the joint.
    pub(crate) fn set_within(&mut self, key: &str, angle: f64) -> Result<()> {
        let limit = controls().iter().find(|x| x.name == key);
        let limit = limit.ok_or_else(|| unknown(key))?;
        self.set(key, angle.clamp(limit.min_deg, limit.max_deg))
    }

    /// Accept a single path, such as left.knee=60, or a bilateral shortcut like knee=60.
    pub fn edit(&mut self, assignment: &str) -> Result<()> {
        let (name, n) = assignment.split_once('=').ok_or_else(|| {
            Error::new(
                "invalid_control",
                "Use joint=degrees",
                "Try --set left.knee=40.",
            )
        })?;
        let degrees = n.trim().parse::<f64>().map_err(|_| {
            Error::new(
                "invalid_control",
                "Angle must be numeric in degrees",
                "Try --set knee=40.",
            )
        })?;
        let name = name.trim();
        if controls().iter().any(|c| c.name == format!("left.{name}")) {
            self.set(&format!("left.{name}"), degrees)?;
            self.set(&format!("right.{name}"), degrees)?;
        } else {
            self.set(name, degrees)?;
        }
        Ok(())
    }

    /// Set a facial action on both sides with `lid_close=1`, or on one with `left.lid_close=1`.
    pub fn express(&mut self, assignment: &str) -> Result<()> {
        expression::edit(&mut self.expression, assignment)
    }

    /// Take away the tone of a resting face that the presets give, so that the actions set next
    /// start from a face at rest. An action set to another strength stays.
    pub fn relax_face(&mut self) {
        for (action, strength) in RESTING_FACE {
            for key in [
                format!("left.{action}"),
                format!("right.{action}"),
                action.to_owned(),
            ] {
                if self.expression.get(&key) == Some(&strength) {
                    self.expression.remove(&key);
                }
            }
        }
    }

    pub fn validate(&self) -> Result<()> {
        expression::strengths(&self.expression, 0.)?;
        for (key, &angle) in &self.angles_deg {
            let limit = controls()
                .iter()
                .find(|x| &x.name == key)
                .ok_or_else(|| unknown(key))?;
            validate_angle(limit, angle)?;
        }
        for v in self.translation_m {
            bounded("translation_m", v, -1000., 1000.)?;
        }
        bounded("breath_l", self.breath_l, 0., MAX_BREATH_L)?;
        if let Some(q) = self.rotation_xyzw {
            let size = q.iter().map(|x| x * x).sum::<f64>().sqrt();
            // Written so that a missing number fails too.
            if size.is_nan() || (size - 1.).abs() >= 1e-3 {
                return Err(Error::new(
                    "invalid_rotation",
                    format!("rotation_xyzw has length {size}"),
                    "Give a unit quaternion, such as [-0.7071, 0, 0, 0.7071] to lie on the back.",
                ));
            }
            if self.support != Support::Free {
                return Err(Error::new(
                    "invalid_support",
                    "Planted feet leave no freedom to turn the whole body",
                    "Set support to free, or remove rotation_xyzw.",
                ));
            }
        }
        if self.support == Support::Turnout
            && (self.angle("left.turnout") != self.angle("right.turnout")
                || self.angle("left.knee") != self.angle("right.knee")
                || self.angles_deg.keys().any(|key| {
                    key.starts_with("pelvis")
                        || key.split_once('.').is_some_and(|(_, name)| {
                            matches!(name, "hip" | "hip_out" | "ankle" | "toes")
                        })
                }))
        {
            return Err(Error::new(
                "invalid_support",
                "Planted turnout requires symmetric knees and turnout with the pelvis and other leg channels free",
                "Use knee and turnout. Omit pelvis channels, hip, hip_out, ankle and toes, or choose a different support mode.",
            ));
        }
        for side in ["left", "right"] {
            let a = |name: &str| self.angle(&format!("{side}.{name}"));
            if (a("shoulder").max(0.) / 170.).powi(2) + (a("abduct").max(0.) / 165.).powi(2)
                > 1.000000001
            {
                return Err(Error::new(
                    "joint_limit",
                    format!(
                        "{side} shoulder={}° with abduct={}° exceeds the combined elevation envelope",
                        a("shoulder"),
                        a("abduct")
                    ),
                    "Reduce shoulder flexion or lateral abduction. See people limits.",
                ));
            }
            if (a("hip").max(0.) / 126.).powi(2) + (a("hip_out") / 54.).powi(2) > 1.000000001 {
                return Err(Error::new(
                    "joint_limit",
                    format!(
                        "{side} hip={}° with hip_out={}° exceeds the combined flexion and abduction envelope",
                        a("hip"),
                        a("hip_out")
                    ),
                    "Reduce hip or hip_out.",
                ));
            }
        }
        Ok(())
    }

    /// Let the fingers hang in their own curl, the little finger most, and sway by some degrees.
    /// The middle joints bend most, as in resting hands (Lee and Jung 2014). The angles are our
    /// choice.
    pub(crate) fn rest_hand(&mut self, side: &str, sway_deg: f64) -> Result<()> {
        for (finger, curl) in [
            ("index", 28.),
            ("middle", 34.),
            ("ring", 38.),
            ("little", 40.),
        ] {
            self.set(&format!("{side}.{finger}"), curl + sway_deg)?;
        }
        Ok(())
    }

    pub fn preset(name: &str) -> Result<Self> {
        let mut p = Self::default();
        let mut both = |key: &str, angle: f64| {
            for s in ["left", "right"] {
                p.angles_deg.insert(format!("{s}.{key}"), angle);
            }
        };
        both("abduct", 10.);
        both("elbow", 12.);
        both("index", 10.);
        both("middle", 14.);
        both("ring", 18.);
        both("little", 20.);
        both("thumb", 12.);
        both("thumb_lift", 13.);
        both("thumb_across", 5.);
        match name {
            // Arms hang relaxed: turned in a little, palms to the thighs, fingers more curled from
            // index to little. At 6 degrees the hands of women and children sink into the hips.
            "stand" | "neutral" => {
                both("abduct", 8.);
                both("arm_twist", -14.);
                both("elbow", 17.);
                both("pronate", 12.);
                both("wrist", 4.);
                both("index", 20.);
                both("middle", 27.);
                both("ring", 32.);
                both("little", 35.);
                // The thumb hangs beside the index finger. With less lift its base bone
                // comes through the skin of heavy people, with more it touches the thigh.
                both("thumb", 15.);
                both("thumb_across", 5.);
                both("thumb_lift", 3.);
            }
            "a-pose" => {
                both("abduct", 40.);
                both("elbow", 3.);
            }
            "t-pose" => {
                both("abduct", 90.);
                both("elbow", 0.);
                both("pronate", 74.);
            }
            "seated" | "sit" => {
                both("hip", 90.);
                both("knee", 90.);
                both("shoulder", 26.);
                both("elbow", 62.);
            }
            "drive" | "forklift" => {
                both("hip", 74.);
                both("knee", 86.);
                both("ankle", 12.);
                both("shoulder", 40.);
                both("abduct", 7.);
                both("elbow", 55.);
                both("pronate", 8.);
                for f in ["index", "middle", "ring", "little"] {
                    both(f, 66.);
                }
                both("thumb", 32.);
                both("thumb_lift", 26.);
                both("thumb_across", 22.);
                p.set("spine", -6.)?;
            }
            "piano" => {
                both("hip", 88.);
                both("knee", 87.);
                both("ankle", -1.);
                both("shoulder", 24.);
                both("abduct", 6.);
                both("elbow", 78.);
                both("pronate", 74.);
                both("wrist", 4.);
                p.set("spine", 7.)?;
                p.set("neck", 15.)?;
            }
            "violin" => {
                both("pronate", 25.);
                p.set("left.shoulder", 56.)?;
                p.set("left.abduct", 22.)?;
                p.set("left.elbow", 97.)?;
                p.set("left.pronate", -58.)?;
                p.set("right.shoulder", 54.)?;
                p.set("right.abduct", 43.)?;
                p.set("right.elbow", 83.)?;
                p.set("gaze", 27.)?;
                p.set("neck", 14.)?;
            }
            "reach" | "prep" => {
                both("shoulder", 36.);
                both("elbow", 48.);
                both("pronate", 50.);
                p.set("spine", 9.)?;
                p.set("neck", 18.)?;
                p.set("right.shoulder", 54.)?;
                p.set("right.elbow", 24.)?;
            }
            "squat" => {
                // The thigh is 70 degrees from vertical, and the shank leans as far as the
                // ankle bends, so the foot stays flat. Any deeper, a trunk that leans far
                // enough to balance sinks into the thighs, as nothing here compresses yet.
                both("hip", 96.);
                both("knee", 96.);
                both("ankle", 26.);
                // Empty-handed, people reach forward for balance, with straight arms, the palms
                // down and the fingers loose. Hands drawn up to the chest with nothing to hold
                // read as claws. The skin of the armpit stays clear of itself here.
                both("abduct", 8.);
                both("shoulder", 110.);
                both("elbow", 8.);
                both("pronate", 78.);
                for (finger, curl) in [
                    ("index", 14.),
                    ("middle", 18.),
                    ("ring", 22.),
                    ("little", 26.),
                ] {
                    both(finger, curl);
                }
                both("thumb", 14.);
                both("thumb_lift", 8.);
                // The trunk leans from the hip with a straight back, the head in line.
                p.set("pelvis", 26.)?;
                p.set("spine", 4.)?;
                p.set("neck", -8.)?;
            }
            "plie" => {
                p.support = Support::Turnout;
                both("knee", 56.);
                both("turnout", 45.);
                both("abduct", 77.);
                both("elbow", 22.);
                both("wrist", 10.);
            }
            _ => {
                return Err(Error::new(
                    "unknown_pose",
                    format!("Unknown pose {name:?}"),
                    "Use people presets --json to list supported poses.",
                ));
            }
        }
        // An awake face holds a little tone. Without it everyone looked sulky. The two poses for
        // rigging keep a face at rest.
        if !matches!(name, "a-pose" | "t-pose") {
            for (action, strength) in RESTING_FACE {
                p.express(&format!("{action}={strength}"))?;
            }
        }
        p.validate()?;
        Ok(p)
    }
}

pub const POSES: &[&str] = &[
    "stand", "a-pose", "t-pose", "seated", "squat", "reach", "drive", "piano", "violin", "plie",
];

fn validate_angle(c: &Control, value: f64) -> Result<()> {
    if value.is_finite() && (c.min_deg..=c.max_deg).contains(&value) {
        return Ok(());
    }
    Err(Error::new(
        "joint_limit",
        format!(
            "{} must be within {}..={} degrees (requested {value})",
            c.name, c.min_deg, c.max_deg
        ),
        if c.name.ends_with(".elbow") && value > c.max_deg {
            "A fitted forearm can contact the upper arm earlier. See fit.elbow_limits in people inspect --json.".into()
        } else {
            format!("Try --set {}=0 or inspect people limits --json.", c.name)
        },
    ))
}

fn unknown(name: &str) -> Error {
    Error::new(
        "unknown_control",
        format!("Unknown control {name:?}"),
        "Use people limits --json. For example, left.knee=45.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranges() {
        for c in controls() {
            for x in [c.min_deg, c.min_deg + 1e-4, c.max_deg - 1e-4, c.max_deg, 0.] {
                Pose::default().set(&c.name, x).unwrap();
            }
            for x in [c.min_deg - 1e-4, c.max_deg + 1e-4, f64::NAN, f64::INFINITY] {
                let e = Pose::default().set(&c.name, x).unwrap_err();
                assert_eq!(e.code, "joint_limit");
                assert!(e.message.contains(&c.name) && e.message.contains(&x.to_string()));
                let mut raw = Pose::default();
                raw.angles_deg.insert(c.name.clone(), x);
                assert_eq!(raw.validate().unwrap_err(), e);
            }
        }
        for key in POSES {
            Pose::preset(key).unwrap();
        }
        let mut p = Pose::default();
        p.edit("knee=70").unwrap();
        assert_eq!(p.angle("right.knee"), 70.);
        assert!(p.edit("right.knee=-1").is_err());
        assert_eq!(p.angle("right.knee"), 70.);
        p.edit("shoulder=160").unwrap();
        p.edit("abduct=110").unwrap();
        assert!(p.validate().is_err());
    }

    #[test]
    fn an_awake_face_holds_a_little_tone_until_it_is_given_an_expression() {
        for key in POSES.iter().filter(|&&k| !matches!(k, "a-pose" | "t-pose")) {
            let p = Pose::preset(key).unwrap();
            // Four actions on both sides, and the lips once. The upper lids stay where they are.
            assert_eq!(p.expression.len(), 9, "{key}");
            assert_eq!(p.expression["left.corner_pull"], 0.13, "{key}");
            assert_eq!(p.expression["right.lid_tighten"], 0.12, "{key}");
            assert!(!p.expression.contains_key("right.lid_close"), "{key}");
            assert_eq!(p.expression["lips_part"], 0.1, "{key}");
        }
        for key in ["a-pose", "t-pose"] {
            assert!(Pose::preset(key).unwrap().expression.is_empty(), "{key}");
        }
        // Only the tone goes. An action already set to another strength stays.
        let mut p = Pose::preset("stand").unwrap();
        p.express("left.cheek_raise=0.6").unwrap();
        p.relax_face();
        p.express("lid_close=1").unwrap();
        let set: Vec<_> = p.expression.keys().map(String::as_str).collect();
        assert_eq!(
            set,
            ["left.cheek_raise", "left.lid_close", "right.lid_close"]
        );
    }
}
