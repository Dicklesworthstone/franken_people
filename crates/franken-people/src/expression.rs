//! Facial actions, named for what the muscles do. The list follows the units by which trained
//! observers score faces, so that a film of a real face can be compared action by action.
//!
//! Every action is a field on the resting head in its authoring frame, in millimetres. It acts
//! before the fit and before the joints, so a lid follows the eye of any person. The lids travel
//! over the globe. Elsewhere the skin slides along a smoothed base, bulges where it is pushed
//! together and thins where it is drawn apart. The shapes are authored. They come from no
//! recording and carry no force or tissue law.
use crate::{Error, Point, Result, bounded, shape::smooth};
use serde::Serialize;
use std::{collections::BTreeMap, sync::OnceLock};

mod lids;
mod mouth;
mod skin;
pub(crate) use lids::{
    aperture as lid_margins, bank as lid_bank, globe as eye_front, turn as lash_turn,
};
pub(crate) use mouth::{Fit, gather_corners};

#[derive(Debug, Clone, Serialize)]
pub struct FaceAction {
    /// Name of the control. The two sides of the face move on their own.
    pub name: String,
    pub muscle: &'static str,
    pub effect: &'static str,
}

/// Surfaces of the resting face that moving skin follows.
pub(crate) struct Base {
    relaxed: skin::Field,
    /// The same with its small forms.
    front: skin::Field,
    cover: lids::Cover,
    lips: mouth::Lips,
}

impl Base {
    /// From the points of the resting skin. Each says whether it lies in a nostril or in the
    /// mouth, and by which share it follows the jaw.
    pub(crate) fn new(points: &[(Point, bool, f64)]) -> Self {
        let skin = points.iter().filter(|p| !p.1).map(|p| p.0);
        let relaxed = skin::relaxed(skin.clone(), 8);
        let front = skin::relaxed(skin.clone(), 1);
        Self {
            cover: lids::Cover::new(skin),
            lips: mouth::Lips::new(points, &relaxed),
            relaxed,
            front,
        }
    }
}

type Row = (Kind, &'static str, &'static str, &'static str);

/// Actions of one side of the face.
const PAIRED: [Row; 15] = [
    (
        Kind::BrowIn,
        "brow_raise_inner",
        "frontalis, middle part",
        "raise the inner end of the brow",
    ),
    (
        Kind::BrowOut,
        "brow_raise_outer",
        "frontalis, outer part",
        "raise the outer half of the brow",
    ),
    (
        Kind::BrowLow,
        "brow_lower",
        "corrugator and depressor supercilii",
        "draw the brow down and inward",
    ),
    (
        Kind::LidUp,
        "lid_raise",
        "levator palpebrae",
        "widen the eye",
    ),
    (
        Kind::Follow,
        "lid_follow",
        "upper and lower lid retractors",
        "carry both lids down with the eyes",
    ),
    (
        Kind::Close,
        "lid_close",
        "orbicularis oculi, lid part",
        "close the eye",
    ),
    (
        Kind::Tight,
        "lid_tighten",
        "orbicularis oculi, lid part",
        "narrow the eye, mostly from below",
    ),
    (
        Kind::Cheek,
        "cheek_raise",
        "orbicularis oculi, outer ring",
        "lift the cheek against the lower lid",
    ),
    (
        Kind::Nose,
        "nose_wrinkle",
        "levator labii superioris alaeque nasi",
        "draw the wing of the nose up",
    ),
    (
        Kind::LipUp,
        "upper_lip_raise",
        "levator labii superioris",
        "raise the upper lip",
    ),
    (
        Kind::CornerUp,
        "corner_pull",
        "zygomaticus major",
        "pull the corner of the mouth up and out, as in a smile",
    ),
    (
        Kind::CornerDown,
        "corner_depress",
        "depressor anguli oris",
        "draw the corner of the mouth down",
    ),
    (
        Kind::Dimple,
        "dimple",
        "buccinator",
        "press the corner of the mouth in",
    ),
    (
        Kind::Stretch,
        "lip_stretch",
        "risorius",
        "draw the corner of the mouth straight out",
    ),
    (
        Kind::LipDown,
        "lower_lip_depress",
        "depressor labii inferioris",
        "lower the lower lip",
    ),
];
/// Actions of the middle.
const SINGLE: [Row; 6] = [
    (
        Kind::Part,
        "lips_part",
        "orbicularis oris, relaxed",
        "part the lips without the jaw",
    ),
    (
        Kind::Press,
        "lip_press",
        "orbicularis oris",
        "press the lips together",
    ),
    (
        Kind::Pucker,
        "pucker",
        "incisivus labii and orbicularis oris",
        "gather the lips as for a kiss",
    ),
    (
        Kind::Funnel,
        "funnel",
        "orbicularis oris",
        "push the open lips forward, as for oh",
    ),
    (
        Kind::ChinUp,
        "chin_raise",
        "mentalis",
        "push the chin and the lower lip up",
    ),
    (
        Kind::Seal,
        "lip_seal",
        "orbicularis oris",
        "keep the lips together while the jaw opens, up to 6 degrees",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    BrowIn,
    BrowOut,
    BrowLow,
    LidUp,
    Follow,
    Close,
    Tight,
    Cheek,
    Nose,
    LipUp,
    CornerUp,
    CornerDown,
    Dimple,
    Stretch,
    LipDown,
    Part,
    Press,
    Pucker,
    Funnel,
    ChinUp,
    Seal,
    Jaw,
}

impl Kind {
    fn mouth(self) -> bool {
        self as usize >= Self::LipUp as usize
    }

    /// Each side has a shape of its own.
    fn paired(self) -> bool {
        PAIRED.iter().any(|p| p.0 == self)
    }
}

/// What the lips do by themselves when the jaw opens. No pose can set it.
const JAW: usize = 2 * PAIRED.len() + SINGLE.len();
pub(crate) const SLOTS: usize = JAW + 1;
/// Strength of every action from 0 to 1, left before right.
pub(crate) type Strengths = [f64; SLOTS];

/// Every facial action, in the order of the exported channels.
pub fn face_actions() -> &'static [FaceAction] {
    static ALL: OnceLock<Vec<FaceAction>> = OnceLock::new();
    ALL.get_or_init(|| {
        let action = |name: String, &(_, _, muscle, effect): &Row| FaceAction {
            name,
            muscle,
            effect,
        };
        let sides = |row: &Row| ["left", "right"].map(|s| action(format!("{s}.{}", row.1), row));
        let paired = PAIRED.iter().flat_map(sides);
        let single = SINGLE.iter().map(|row| action(row.1.into(), row));
        paired.chain(single).collect()
    })
}

fn unknown(name: &str) -> Error {
    let near = face_actions()
        .iter()
        .filter(|a| {
            name.split(['.', '_'])
                .any(|w| w.len() > 2 && a.name.contains(w))
        })
        .map(|a| a.name.as_str())
        .take(4)
        .collect::<Vec<_>>();
    Error::new(
        "invalid_expression",
        format!("Unknown facial action {name}"),
        if near.is_empty() {
            "List them with people limits.".into()
        } else {
            format!("Did you mean {}?", near.join(", "))
        },
    )
}

/// Whether an action is on. The shape that an open jaw gives the lips does not count.
pub(crate) fn any(s: &Strengths) -> bool {
    s[..JAW].iter().any(|&s| s > 0.)
}

/// Check the strengths of a pose and put them in order. Lips that are to stay sealed have only
/// as much to do as the jaw opens.
pub(crate) fn strengths(given: &BTreeMap<String, f64>, jaw_deg: f64) -> Result<Strengths> {
    let mut out = [0.; SLOTS];
    for (name, &value) in given {
        let slot = face_actions()
            .iter()
            .position(|a| &a.name == name)
            .ok_or_else(|| unknown(name))?;
        out[slot] = bounded(name, value, 0., 1.)?;
    }
    let seal = &mut out[slot_of(Kind::Seal, 0)];
    let held = *seal;
    *seal *= (jaw_deg / mouth::SEALED_DEG).clamp(0., 1.);
    out[JAW] = (jaw_deg / mouth::JAW_DEG).clamp(0., 1.) * (1. - held);
    Ok(out)
}

/// Read `lid_close=1` for both sides or `left.lid_close=1` for one.
pub(crate) fn edit(given: &mut BTreeMap<String, f64>, assignment: &str) -> Result<()> {
    let wrong = || {
        Error::new(
            "invalid_expression",
            format!("Cannot read {assignment}"),
            "Use action=strength with a strength from 0 to 1, such as lid_close=1.",
        )
    };
    let (name, value) = assignment.split_once('=').ok_or_else(wrong)?;
    let value = value.trim().parse::<f64>().map_err(|_| wrong())?;
    let name = name.trim();
    let mut found = false;
    for action in face_actions() {
        let both = action.name.split_once('.').map(|(_, n)| n);
        if action.name == name || both == Some(name) {
            given.insert(action.name.clone(), bounded(name, value, 0., 1.)?);
            found = true;
        }
    }
    if found { Ok(()) } else { Err(unknown(name)) }
}

/// One shape in the exported file. A lid turns about the globe, so closing it takes two shapes in
/// a row. A single straight path would cut through the eye.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Channel {
    pub slot: usize,
    pub knot: Knot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Knot {
    Only,
    Half,
    Full,
    /// What both sides of a paired action of the lips do together beyond their own shapes. It is
    /// on as far as both are.
    Both,
}

/// `side` is 0 for the left and 1 for the right.
fn slot_of(kind: Kind, side: usize) -> usize {
    match PAIRED.iter().position(|p| p.0 == kind) {
        Some(i) => 2 * i + side,
        None => 2 * PAIRED.len() + kind as usize - SINGLE[0].0 as usize,
    }
}

fn kind_of(slot: usize) -> Kind {
    match slot.checked_sub(2 * PAIRED.len()) {
        Some(_) if slot == JAW => Kind::Jaw,
        Some(i) => SINGLE[i].0,
        None => PAIRED[slot / 2].0,
    }
}

impl Channel {
    pub(crate) fn kind(self) -> Kind {
        kind_of(self.slot)
    }

    /// +1 on the left side of the body, -1 on the right and 0 for an action of the middle.
    pub(crate) fn side(self) -> f64 {
        if self.slot < 2 * PAIRED.len() {
            1. - 2. * (self.slot % 2) as f64
        } else {
            0.
        }
    }

    /// Strength that this shape stands for.
    pub(crate) fn at(self) -> f64 {
        if self.knot == Knot::Half { 0.5 } else { 1. }
    }

    /// Whether this shape moves the lips.
    pub(crate) fn of_mouth(self) -> bool {
        self.kind().mouth()
    }

    /// How far the jaw is open when this shape is on, in degrees. Other actions do not need it.
    pub(crate) fn jaw_deg(self) -> f64 {
        self.at()
            * match self.kind() {
                Kind::Seal => mouth::SEALED_DEG,
                Kind::Jaw => mouth::JAW_DEG,
                _ => 0.,
            }
    }

    pub(crate) fn name(self) -> String {
        let name = match self.kind() {
            Kind::Jaw => "jaw_open",
            _ => &face_actions()[self.slot].name,
        };
        match self.knot {
            Knot::Half => format!("{name}.half"),
            Knot::Both => format!("{}.both", PAIRED[self.slot / 2].1),
            _ => name.into(),
        }
    }

    /// How far this shape is on for the given strengths.
    pub(crate) fn weight(self, s: &Strengths) -> f64 {
        if self.knot == Knot::Both {
            let only = |slot| Channel {
                slot,
                knot: Knot::Only,
            };
            return shared(only(self.slot), s) * shared(only(self.slot + 1), s);
        }
        let s = shared(self, s);
        match self.knot {
            Knot::Only | Knot::Both => s,
            Knot::Half => 1. - (2. * s - 1.).abs(),
            Knot::Full => (2. * s - 1.).max(0.),
        }
    }
}

/// How much of one action is lost to another. A lid, a lip and a corner of the mouth each have
/// one place, however many muscles pull on them.
const YIELDS: &[(Kind, &[(Kind, f64)])] = &[
    (Kind::BrowIn, &[(Kind::Close, 0.35)]),
    (Kind::BrowOut, &[(Kind::Close, 0.35)]),
    // A smile lifts the cheek into the groove beside the wing of the nose, which a wrinkled nose
    // draws up as well. Together they folded the skin under the nostril of the example woman.
    (Kind::Nose, &[(Kind::CornerUp, 0.35), (Kind::LipUp, 0.18)]),
    (
        Kind::LidUp,
        &[(Kind::Close, 1.), (Kind::BrowLow, 0.3), (Kind::Nose, 0.2)],
    ),
    (
        Kind::LipUp,
        &[
            (Kind::Nose, 0.3),
            (Kind::CornerUp, 0.3),
            (Kind::Part, 0.25),
            (Kind::Funnel, 0.55),
            (Kind::ChinUp, 0.35),
            (Kind::Pucker, 0.5),
        ],
    ),
    (
        Kind::LipDown,
        &[
            (Kind::Part, 0.25),
            (Kind::Funnel, 0.45),
            (Kind::ChinUp, 0.8),
            (Kind::Press, 0.65),
        ],
    ),
    (Kind::Part, &[(Kind::Funnel, 0.6), (Kind::Pucker, 0.3)]),
    (
        Kind::Press,
        &[(Kind::Funnel, 0.8), (Kind::Part, 0.6), (Kind::Pucker, 0.6)],
    ),
    // Raising the chin pushes up against the lower lip. Once the lips
    // are pressed together the upper lip resists that extra travel.
    (Kind::ChinUp, &[(Kind::Press, 0.27)]),
    (Kind::Funnel, &[(Kind::Pucker, 0.8), (Kind::ChinUp, 0.3)]),
    (
        Kind::CornerUp,
        &[
            (Kind::Pucker, 0.9),
            (Kind::Funnel, 0.65),
            (Kind::ChinUp, 0.65),
        ],
    ),
    (
        Kind::CornerDown,
        &[(Kind::CornerUp, 0.5), (Kind::Pucker, 0.5)],
    ),
    (
        Kind::Dimple,
        &[
            (Kind::CornerUp, 0.9),
            (Kind::Stretch, 0.6),
            (Kind::Pucker, 0.8),
        ],
    ),
    (
        Kind::Stretch,
        &[
            (Kind::CornerUp, 0.7),
            (Kind::CornerDown, 0.5),
            (Kind::Pucker, 0.95),
            (Kind::Funnel, 0.4),
            (Kind::Press, 0.3),
        ],
    ),
];

/// Strength of one action once the others have had their say. A raised cheek pushes the lower lid
/// up as tightening does, frown, cheek and tightening each let the upper lid down a little, and
/// all give way as the eye shuts.
fn shared(channel: Channel, s: &Strengths) -> f64 {
    // An action of the middle meets the mean of both sides.
    let of = |kind: Kind| match channel.side() {
        0. => 0.5 * (s[slot_of(kind, 0)] + s[slot_of(kind, 1)]),
        _ => s[slot_of(kind, channel.slot % 2)],
    };
    let mut own = s[channel.slot];
    // Raising the lid opposes its downward travel. Preserve each action
    // through the other's range, including an authored wide-eyed glance.
    if channel.kind() == Kind::LidUp {
        own *= 1. - 0.285 * of(Kind::Follow);
    }

    let tight = || 1. - (1. - of(Kind::Tight)) * (1. - 0.85 * of(Kind::Cheek));
    match channel.kind() {
        Kind::Close => {
            let left = |kind, share: f64| 1. - share * of(kind);
            1. - (1. - own)
                * left(Kind::Tight, 0.11)
                * left(Kind::Cheek, 0.05)
                * left(Kind::BrowLow, 0.07)
        }
        // Closing already carries the upper rim to the lower one. Adding
        // gaze travel on top would take the upper lid through its partner.
        Kind::Follow => {
            own * (1. - of(Kind::Close))
                * (1. - 0.30 * tight())
                * (1. - 0.045 * of(Kind::BrowLow))
                * (1. - 0.10 * of(Kind::LidUp))
        }
        Kind::Tight => (1. - of(Kind::Close)) * tight() * (1. - 0.25 * of(Kind::Follow)),
        kind => match YIELDS.iter().find(|y| y.0 == kind) {
            Some((_, to)) => to.iter().fold(own, |own, &(by, lost)| {
                // Most of the way is lost early, while both would still add up.
                let by = of(by);
                own * (1. - lost * by * (2. - by))
            }),
            None => own,
        },
    }
}

pub(crate) fn channels() -> impl Iterator<Item = Channel> {
    (0..SLOTS).flat_map(|slot| {
        // Lids and jaws turn, and lips that gather thicken as they narrow. A straight line would
        // miss their middle.
        let knots: &[Knot] = match kind_of(slot) {
            Kind::Close | Kind::Follow | Kind::Pucker | Kind::Seal | Kind::Jaw => {
                &[Knot::Half, Knot::Full]
            }
            // The left side also carries what the lips do when both sides act.
            kind if kind.mouth() && kind.paired() && slot % 2 == 0 => &[Knot::Only, Knot::Both],
            _ => &[Knot::Only],
        };
        knots.iter().map(move |&knot| Channel { slot, knot })
    })
}

/// Where a point of the resting head goes when one channel is fully on. `None` if it stays.
/// `jaw` is the share by which the point follows the jaw, and the fit of the person.
pub(crate) fn moved(base: &Base, channel: Channel, p: Point, jaw: (f64, &Fit)) -> Option<Point> {
    let side = channel.side();
    if channel.kind().mouth() {
        let crossed = channel.knot == Knot::Both;
        let side = if side == 0. || crossed {
            1f64.copysign(p[0])
        } else {
            side
        };
        let far = p[0] * side < -mouth::ACROSS;
        let to =
            (!far).then(|| mouth::moved(base, channel.kind(), side, channel.at(), p, jaw, crossed));
        return to.filter(|q| *q != p);
    }
    // Work on the left half. The authored face is not quite symmetric, so the lids are told
    // which eye they belong to.
    let q = [p[0] * side, p[1], p[2]];
    if channel.kind() == Kind::Follow {
        let [_, y, z] = lids::follow(side, channel.at(), q)?;
        return Some([p[0], y, z]);
    }
    if channel.kind() == Kind::Close {
        let rise = lids::rise(Kind::Close, side, channel.at(), q);
        let rise = base.cover.travel(side, channel.at(), q, rise);
        let to = [q[0], q[2] + rise];
        let rim = lids::outer_rim([to[0], q[1], to[1]], channel.at());
        if q[1] >= -40. || (rise == 0. && rim == 0.) {
            return None;
        }
        let y = if rise == 0. {
            q[1]
        } else {
            base.cover.follow(side, channel.at(), q, to)
        };
        return Some([p[0], y - rim, to[1]]);
    }
    let front = smooth(q[1], -24., -46.);
    if front == 0. || q[0] < -skin::ACROSS {
        return None;
    }
    let [dx, dz] = skin::slide(channel.kind(), side, channel.at(), q);
    let mut extra = skin::relief(channel.kind(), side, channel.at(), q);
    if channel.kind() == Kind::Nose {
        let by = |x, z| skin::slide(Kind::Nose, side, 1., [x, q[1], z]);
        extra += mouth::drawn_lip(base, side, q, by);
    }
    let brow = skin::raises_brow(channel.kind());
    if brow {
        // Skin from the hollow above the eye lies on the bone of the brow once it is up there, and
        // the pad under the brow flattens against it.
        let hollow = (q[1] - base.front.at([p[0], 1702.])).max(0.);
        let hollow = hollow * smooth(1702. - q[2], 0., 3.) * smooth(q[0], 6., 15.);
        let pad = (base.relaxed.at([p[0], p[2]]) - q[1]).max(0.);
        extra += (0.7 * pad - 0.5 * hollow) * (dz / 7.).max(0.);
    }
    if dx == 0. && dz == 0. && extra == 0. {
        return None;
    }
    let to = [q[0] + front * dx, q[2] + front * dz];
    // A brow draws skin off the eye and up over the bone.
    let on_eye = if brow { 0. } else { lids::hold(side, q) };
    let dy = on_eye * (lids::globe(to) - lids::globe([q[0], q[2]]))
        + (1. - on_eye) * (base.relaxed.at([to[0] * side, to[1]]) - base.relaxed.at([p[0], p[2]]))
        + front * extra;
    let mut out = [to[0] * side, p[1] + dy, to[1]];
    if brow {
        // The medial canthus is tethered even when a raised brow is
        // pulling the skin of the nose. Leave the depth of the recess
        // alone, as well as the two margins that turn around it.
        let centre = lids::EYE;
        let r = (q[0] - centre[0] + 12.5).hypot(q[2] - centre[2] + 2.);
        out = crate::math::mix(p, out, smooth(r, 1.75, 5.75));
    }
    (out != p).then_some(out)
}

/// Where a place in the brow goes. Most of the skin that a closing lid needs comes from under the
/// hairs.
pub(crate) fn brow_moved(base: &Base, channel: Channel, p: Point, fit: &Fit) -> Option<Point> {
    let to = moved(base, channel, p, (0., fit))?;
    let share = if matches!(channel.kind(), Kind::Close | Kind::Follow) {
        0.3
    } else {
        1.
    };
    Some([0, 1, 2].map(|k| p[k] + share * (to[k] - p[k])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(set: &[(&str, f64)]) -> BTreeMap<String, f64> {
        set.iter().map(|&(k, v)| (k.to_string(), v)).collect()
    }

    fn weights(set: &[(&str, f64)], jaw_deg: f64) -> BTreeMap<String, f64> {
        let s = strengths(&given(set), jaw_deg).unwrap();
        channels().map(|c| (c.name(), c.weight(&s))).collect()
    }

    #[test]
    fn one_name_reaches_both_sides_or_one() {
        let mut set = BTreeMap::new();
        edit(&mut set, " lid_close = 0.5").unwrap();
        assert_eq!(
            set,
            given(&[("left.lid_close", 0.5), ("right.lid_close", 0.5)])
        );
        edit(&mut set, "right.lid_close=1").unwrap();
        edit(&mut set, "pucker=0.25").unwrap();
        let want = [
            ("left.lid_close", 0.5),
            ("right.lid_close", 1.),
            ("pucker", 0.25),
        ];
        assert_eq!(set, given(&want));
    }

    #[test]
    fn wrong_names_and_strengths_are_refused() {
        for text in [
            "smile=1",
            "left.pucker=1",
            "middle.lid_close=1",
            "=1",
            "jaw_open=1",
        ] {
            let mut set = BTreeMap::new();
            assert_eq!(
                edit(&mut set, text).unwrap_err().code,
                "invalid_expression",
                "{text}"
            );
            assert!(set.is_empty());
        }
        for text in ["pucker", "pucker=", "pucker=much", "pucker=1=1"] {
            assert!(edit(&mut BTreeMap::new(), text).is_err(), "{text}");
        }
        for value in [-0.01, 1.01, f64::NAN, f64::INFINITY] {
            assert!(edit(&mut BTreeMap::new(), &format!("pucker={value}")).is_err());
            assert!(strengths(&given(&[("pucker", value)]), 0.).is_err());
        }
        let e = edit(&mut BTreeMap::new(), "eye_close=1").unwrap_err();
        assert!(e.to_string().contains("lid_close"), "{e}");
    }

    #[test]
    fn slots_and_names_agree() {
        for (slot, action) in face_actions().iter().enumerate() {
            let c = Channel {
                slot,
                knot: Knot::Only,
            };
            let side = ["", "left.", "right."][(c.side() + 3.) as usize % 3];
            assert_eq!(
                slot_of(c.kind(), slot % 2 * usize::from(!side.is_empty())),
                slot
            );
            assert!(action.name.starts_with(side), "{} {side}", action.name);
        }
        assert_eq!(kind_of(JAW), Kind::Jaw);
    }

    /// What the lips do when both sides act is on as far as both sides are.
    #[test]
    fn both_sides_together_go_by_both_strengths() {
        for s in [0., 0.3, 1.] {
            let w = weights(&[("left.corner_pull", s), ("right.corner_pull", 0.5)], 0.);
            assert!((w["corner_pull.both"] - 0.5 * s).abs() < 1e-12);
        }
        assert_eq!(
            weights(&[("left.lip_stretch", 1.)], 0.)["lip_stretch.both"],
            0.
        );
        let names = weights(&[], 0.);
        let both: Vec<_> = names.keys().filter(|n| n.ends_with(".both")).collect();
        assert_eq!(both.len(), 6, "{both:?}");
        assert!(
            both.iter()
                .all(|n| !n.contains("brow") && !n.contains("lid"))
        );
    }

    #[test]
    fn a_blink_spends_only_its_own_eyes_follow_travel() {
        for close in [0., 0.25, 0.5, 0.75, 1.] {
            let w = weights(
                &[
                    ("left.lid_follow", 1.),
                    ("left.lid_close", close),
                    ("right.lid_follow", 1.),
                ],
                0.,
            );
            assert_eq!(
                w["left.lid_follow"] + 0.5 * w["left.lid_follow.half"],
                1. - close
            );
            assert_eq!(w["right.lid_follow"], 1.);
            assert_eq!(w["right.lid_close"], 0.);
        }
    }

    /// Two shapes in a row stand for the same strength as one.
    #[test]
    fn shapes_in_a_row_add_up_to_the_strength() {
        for s in [0., 0.1, 0.5, 0.8, 1.] {
            let w = weights(&[("pucker", s)], 0.);
            assert!((0.5 * w["pucker.half"] + w["pucker"] - s).abs() < 1e-12);
            assert!(w["pucker.half"] == 0. || w["pucker"] == 0. || s > 0.5);
        }
        assert_eq!(weights(&[("pucker", 0.5)], 0.)["pucker.half"], 1.);
        assert_eq!(weights(&[("pucker", 1.)], 0.)["pucker"], 1.);
    }

    #[test]
    fn an_action_alone_has_its_full_strength() {
        assert!(weights(&[], 0.).values().all(|w| *w == 0.));
        for action in face_actions().iter().filter(|a| a.name != "lip_seal") {
            let on = weights(&[(action.name.as_str(), 1.)], 0.);
            for (name, w) in on {
                // Cheeks and brows take a little of the lids along.
                if name.contains("lid_") && action.name != name {
                    assert!((0. ..=0.86).contains(&w), "{} {name} {w}", action.name);
                } else {
                    assert_eq!(w, f64::from(u8::from(name == action.name)), "{name}");
                }
            }
        }
    }

    /// Every mix stays between nothing and full strength, and what a shut eye or gathered lips
    /// leave no room for gives way.
    #[test]
    fn mixed_actions_share_their_place() {
        let names: Vec<_> = face_actions().iter().map(|a| a.name.as_str()).collect();
        for &a in &names {
            for &b in &names {
                for s in [0.5, 1.] {
                    let w = weights(&[(a, 1.), (b, s)], 3.);
                    assert!(
                        w.values().all(|w| (0. ..=1.).contains(w)),
                        "{a} {b} {s} {w:?}"
                    );
                }
            }
        }
        let shut = [
            ("left.lid_close", 1.),
            ("left.lid_raise", 1.),
            ("left.lid_tighten", 1.),
        ];
        let w = weights(&shut, 0.);
        assert_eq!(
            [
                w["left.lid_close"],
                w["left.lid_raise"],
                w["left.lid_tighten"]
            ],
            [1., 0., 0.]
        );
        let w = weights(&[("pucker", 1.), ("left.lip_stretch", 1.)], 0.);
        assert!(w["pucker"] == 1. && w["left.lip_stretch"] < 0.1);
        let together = weights(&[("chin_raise", 1.), ("lip_press", 1.)], 0.);
        assert_eq!(together["lip_press"], 1.);
        assert!((0.5..1.).contains(&together["chin_raise"]));
    }

    /// Sealed lips have as much to do as the jaw opens, and an open jaw brings its own shape along
    /// unless they are sealed.
    #[test]
    fn lips_know_how_far_the_jaw_is_open() {
        let of = |seal, deg| {
            let s = strengths(&given(&[("lip_seal", seal)]), deg).unwrap();
            [s[slot_of(Kind::Seal, 0)], s[JAW]]
        };
        assert_eq!(of(1., 0.), [0., 0.]);
        assert_eq!(of(1., mouth::SEALED_DEG), [1., 0.]);
        assert_eq!(of(1., 2. * mouth::SEALED_DEG), [1., 0.]);
        assert_eq!(of(0.5, 0.5 * mouth::SEALED_DEG)[0], 0.25);
        assert_eq!(of(0., mouth::JAW_DEG), [0., 1.]);
        assert_eq!(of(0., 0.5 * mouth::JAW_DEG), [0., 0.5]);
    }
}
