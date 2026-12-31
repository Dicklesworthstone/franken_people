//! Forward kinematics on fitted head offsets. Local rest axes are parallel to model axes.
use crate::{
    Body, Error, JOINTS, Point, Pose, Result, Support,
    expression::{self, SLOTS, Strengths},
    hand::{Digits, HandAxes},
    math::*,
};
use serde::Serialize;

const X: Point = [1., 0., 0.];
const Y: Point = [0., 1., 0.];
const Z: Point = [0., 0., 1.];
const DOWN: Point = [0., 0., -1.];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Right => "R",
        }
    }
    pub(crate) fn sign(self) -> f64 {
        match self {
            Self::Left => 1.,
            Self::Right => -1.,
        }
    }
    /// Index of the upper arm. The hand and digits follow at fixed offsets.
    pub(crate) fn arm(self) -> usize {
        match self {
            Self::Left => 50,
            Self::Right => 76,
        }
    }
}

/// A compact pose, without generating the surface. Use Body::skin_frame to evaluate vertices.
#[derive(Debug, Clone)]
pub struct Frame {
    pub(crate) body_id: String,
    pub(crate) local: Vec<Q>,
    pub(crate) world: Vec<Q>,
    pub(crate) heads: Vec<Point>,
    pub(crate) shift: Point,
    pub(crate) strengths: Strengths,
    pub(crate) breath_l: f64,
    pub(crate) tick: Option<crate::playback::Tick>,
}

#[derive(Debug, Serialize)]
pub struct Landmark<'a> {
    pub name: &'a str,
    pub index: usize,
    pub parent: Option<usize>,
    /// Parent-local head translation. For the root this is its world position.
    pub local_translation_m: Point,
    pub side: Option<Side>,
    pub head_m: Point,
    pub tail_m: Point,
    pub world_xyzw: [f64; 4],
    pub local_xyzw: [f64; 4],
}

impl Frame {
    pub fn heads(&self) -> &[Point] {
        &self.heads
    }
    pub fn shift_m(&self) -> Point {
        self.shift
    }
    /// Whether a facial action is on. Only the detailed head shows it.
    pub fn expressive(&self) -> bool {
        expression::any(&self.strengths)
    }
    pub fn orientation(&self, index: usize) -> Option<[f64; 4]> {
        self.world.get(index).map(Q::to_array)
    }
    pub fn local_orientation(&self, index: usize) -> Option<[f64; 4]> {
        self.local.get(index).map(Q::to_array)
    }
    pub fn body_id(&self) -> &str {
        &self.body_id
    }

    pub(crate) fn check(&self, b: &Body) -> Result<()> {
        if self.body_id != b.person().id {
            return Err(Error::new(
                "frame_mismatch",
                "A frame belongs to a different fitted body",
                "Evaluate this pose on the current body first.",
            ));
        }
        Ok(())
    }
    pub(crate) fn transform(&self, b: &Body, i: usize, p: Point) -> Point {
        add(
            self.heads[i],
            rot(self.world[i], sub(p, b.joints[i].head_m)),
        )
    }
    pub(crate) fn local_translation(&self, b: &Body, i: usize) -> Point {
        let joint = &b.joints[i];
        match joint.parent {
            Some(parent) => sub(joint.head_m, b.joints[parent].head_m),
            None => self.heads[i],
        }
    }
    pub fn landmark<'a>(&self, b: &'a Body, name: &str) -> Result<Landmark<'a>> {
        self.check(b)?;
        let i = b.index(name)?;
        let j = &b.joints[i];
        Ok(Landmark {
            name: &j.name,
            index: i,
            parent: j.parent,
            local_translation_m: self.local_translation(b, i),
            side: match j.name.rsplit_once('.') {
                Some((_, "L")) => Some(Side::Left),
                Some((_, "R")) => Some(Side::Right),
                _ => None,
            },
            head_m: self.heads[i],
            tail_m: self.transform(b, i, j.tail_m),
            world_xyzw: self.world[i].to_array(),
            local_xyzw: self.local[i].to_array(),
        })
    }
    pub fn contact_drift_m(&self, b: &Body) -> Result<[f64; 2]> {
        self.check(b)?;
        Ok(FOOT_STATIONS.map(|sites| {
            sites
                .into_iter()
                .map(|j| dist(self.heads[j], b.joints[j].head_m))
                .fold(0., f64::max)
        }))
    }
}

/// Vertebral joints that share the spine, lean and twist controls.
pub(crate) const TRUNK: [(usize, f64); 5] =
    [(41, 0.26), (42, 0.23), (43, 0.21), (44, 0.18), (47, 0.12)];

/// Clavicle elevation for an arm elevation in degrees, with its slope. The clavicle joins
/// in gradually around 32 degrees, so the shoulder never changes speed abruptly.
pub(crate) fn collar(elevation: f64) -> (f64, f64) {
    const ONSET: f64 = 32.;
    const EASE: f64 = 12.;
    const SHARE: f64 = 0.28;
    let past = elevation - (ONSET - EASE);
    if past <= 0. {
        (0., 0.)
    } else if past < 2. * EASE {
        (
            SHARE * past * past / (4. * EASE),
            SHARE * past / (2. * EASE),
        )
    } else {
        (SHARE * (elevation - ONSET), SHARE)
    }
}

/// Ankle and the five toe bases on each side. These are kinematic proxies.
pub(crate) const FOOT_STATIONS: [[usize; 6]; 2] = [[6, 7, 9, 12, 15, 18], [26, 27, 29, 32, 35, 38]];

pub(crate) fn inverse(mut q: Q) -> Q {
    *q.conjugate()
}
pub(crate) fn product(qs: &[Q]) -> Q {
    qs.iter().copied().fold(Q::identity(), compose)
}

/// Chosen rise of the shoulders on a quiet breath for the 1.8 m form.
const SHOULDER_RISE_M: f64 = 0.002;

impl Body {
    pub fn bind_frame(&self) -> Frame {
        Frame {
            body_id: self.person.id.clone(),
            tick: None,
            local: vec![Q::identity(); JOINTS],
            world: vec![Q::identity(); JOINTS],
            heads: self.joints.iter().map(|b| b.head_m).collect(),
            shift: [0.; 3],
            strengths: [0.; SLOTS],
            breath_l: 0.,
        }
    }

    // In the turned-out sagittal plane, bend the shank first. Rotate the
    // resultant back to the bind ankle's anterior coordinate. The descending
    // branch keeps the pelvis above the foot. The ankle restores foot pitch.
    fn turnout_angles(&self, base: usize, knee: f64) -> Result<(f64, f64)> {
        let at = |i: usize| self.joints[base + i].head_m;
        let v = add(sub(at(2), at(0)), rot(axis(X, knee), sub(at(4), at(2))));
        let reach = v[1].hypot(v[2]);
        let initial = at(4)[1] - at(0)[1];
        let hip = (v[1].atan2(-v[2]) - (initial / reach).asin()).to_degrees();
        let ankle = knee - hip;
        for (name, value) in [("hip", hip), ("ankle", ankle)] {
            let full = format!("{}.{name}", if base == 2 { "left" } else { "right" });
            if let Err(mut err) = Pose::default().set(&full, value) {
                err.message = format!("Planted turnout at {knee}° knee flexion. {}", err.message);
                err.hint = "Reduce bilateral knee flexion or release the feet.".into();
                return Err(err);
            }
        }
        Ok((hip, ankle))
    }

    pub fn pose(&self, p: &Pose) -> Result<Frame> {
        p.validate()?;
        self.articulate(p)
    }

    /// Evaluate angles that already satisfy Pose::validate.
    pub(crate) fn articulate(&self, p: &Pose) -> Result<Frame> {
        self.check_elbows(p)?;
        self.rotate_joints(p)
    }

    /// The correction tests still cover the final knot even on a large
    /// arm whose forearm meets the upper arm before that angle.
    #[cfg(test)]
    pub(crate) fn probe_bend(&self, p: &Pose) -> Result<Frame> {
        p.validate()?;
        self.rotate_joints(p)
    }

    fn rotate_joints(&self, p: &Pose) -> Result<Frame> {
        let mut local = vec![Q::identity(); JOINTS];
        // The hips and the spine are measured from the pelvis, so both ride on it.
        local[0] = product(&[
            axis(Z, p.angle("pelvis_turn")),
            axis(Y, p.angle("pelvis_list")),
            axis(X, p.angle("pelvis")),
        ]);
        if let Some(q) = p.rotation_xyzw {
            local[0] = compose(turn(q), local[0]);
        }
        for (i, share) in TRUNK {
            local[i] = product(&[
                axis(Z, p.angle("twist") * share),
                axis(Y, p.angle("lean") * share),
                axis(X, p.angle("spine") * share),
            ]);
        }
        for q in &mut local[100..104] {
            *q = product(&[axis(Z, p.angle("gaze") / 4.), axis(X, p.angle("neck") / 4.)]);
        }
        local[104] = axis(X, p.angle("jaw"));
        for side in [Side::Left, Side::Right] {
            let s = side.sign();
            let a = |channel: &str| p.angle(&format!("{}.{channel}", side.name()));
            let hip = if side == Side::Left { 2 } else { 22 };
            let (flexion, dorsiflexion) = if p.support == Support::Turnout {
                self.turnout_angles(hip, a("knee"))?
            } else {
                (a("hip"), a("ankle"))
            };
            local[hip] = product(&[
                axis(Z, s * a("turnout")),
                axis(X, -flexion),
                axis(Y, -s * a("hip_out")),
            ]);
            local[hip + 2] = axis(X, a("knee"));
            local[hip + 4] = product(&[axis(X, -dorsiflexion), axis(Y, s * a("invert"))]);
            for toe in [5, 7, 10, 13, 16] {
                local[hip + toe] = axis(X, -a("toes"));
            }
            self.arm(p, side, &mut local);
            let eye = self.index(&format!("eye.{}", side.suffix()))?;
            // Both eyes tilt about the line through them first. Whatever they look at, near or far
            // to the side, then needs the same height of both.
            local[eye] = product(&[
                axis(X, -p.angle("eyes_up")),
                axis(Z, p.angle("eyes") - s * p.angle("converge")),
            ]);
        }
        let mut frame = self.forward(local, p.support, p.translation_m);
        frame.strengths = expression::strengths(&p.expression, p.angle("jaw"))?;
        frame.breath_l = p.breath_l;
        Ok(frame)
    }

    fn arm(&self, p: &Pose, side: Side, q: &mut [Q]) {
        let s = side.sign();
        let base = side.arm();
        let at = |i: usize| self.joints[base + i].head_m;
        let prefix = side.name();
        let a = |key: &str| p.angle(&format!("{prefix}.{key}"));
        // Remove the measured bind abduction and pre-flexion from each subject first.
        let lower = arc(sub(at(2), at(0)), DOWN);
        let straight = compose(arc(rot(lower, sub(at(4), at(2))), DOWN), lower);
        let lift = a("shoulder");
        let lateral = a("abduct");
        let elevation = lift.max(0.).hypot(lateral.max(0.));
        let (assist, _) = collar(elevation);
        // A fixed angle per litre over-lifts a broad shoulder. Use the
        // fraction of this person's quiet breath and the fitted lever arm
        // from the collar pivot to the top of the arm.
        let ride = if p.breath_l > 0. {
            // Keep the slope continuous at one quiet breath. For a large
            // explicit input on a small body the shoulder excursion tends
            // to twice its quiet value. The trunk still receives every litre.
            let fraction = p.breath_l / self.quiet_breath_l();
            let lift = if fraction <= 1. {
                fraction
            } else {
                2. - fraction.recip()
            };
            let rise = SHOULDER_RISE_M * (self.person.height_m / 1.8) * lift;
            let span = (at(0)[0] - self.joints[base - 2].head_m[0]).abs();
            rise.atan2(span).to_degrees()
        } else {
            0.
        };
        let shrug = axis(Y, -s * (assist + ride));
        q[base - 2] = shrug;
        let upper = product(&[
            axis(X, -lift),
            axis(Y, -s * lateral),
            axis(Z, s * a("arm_twist")),
        ]);
        q[base] = product(&[inverse(shrug), upper, lower]);
        let elbow = axis(X, -a("elbow"));
        let pronation = axis(DOWN, s * a("pronate"));
        let half = axis(DOWN, s * a("pronate") * 0.5);
        q[base + 2] = product(&[inverse(lower), elbow, half, straight]);
        q[base + 3] = product(&[inverse(straight), half, straight]);
        // The palm frame comes from the MCPs. The wrist follows the forearm at zero flexion.
        let HandAxes {
            line: palm_line,
            palm,
            radial,
        } = self.hand_axes(side);
        let palm_normal = mul(X, -s);
        let forward = arc(palm_line, DOWN);
        let flat = unit([0., 0., 1.]);
        let n = rot(forward, palm);
        let twist = dot(cross(n, palm_normal), flat)
            .atan2(dot(n, palm_normal))
            .to_degrees();
        let wrist = product(&[
            axis(flat, twist),
            forward,
            axis(cross(palm_line, palm), a("wrist")),
            axis(cross(palm_line, radial), a("deviation")),
        ]);
        let hand = product(&[upper, elbow, pronation, wrist]);
        let forearm = product(&[upper, elbow, pronation, straight]);
        q[base + 4] = compose(inverse(forearm), hand);
        self.bend_digits(side, &Digits::of(p, side), q);
    }

    pub(crate) fn forward(&self, local: Vec<Q>, support: Support, mut shift: Point) -> Frame {
        let mut heads = Vec::with_capacity(JOINTS);
        let mut world = Vec::with_capacity(JOINTS);
        for (i, j) in self.joints.iter().enumerate() {
            let (head, q) = match j.parent {
                None => (j.head_m, local[i]),
                Some(parent) => (
                    add(
                        heads[parent],
                        rot(world[parent], sub(j.head_m, self.joints[parent].head_m)),
                    ),
                    compose(world[parent], local[i]),
                ),
            };
            heads.push(head);
            world.push(q);
        }
        let correction = |i: usize| sub(self.joints[i].head_m, heads[i]);
        shift = add(
            shift,
            match support {
                Support::Both | Support::Turnout => mix(correction(6), correction(26), 0.5),
                Support::Left => correction(6),
                Support::Right => correction(26),
                Support::Free => [0.; 3],
            },
        );
        for head in &mut heads {
            *head = add(*head, shift);
        }
        Frame {
            body_id: self.person.id.clone(),
            tick: None,
            local,
            world,
            heads,
            shift,
            strengths: [0.; SLOTS],
            breath_l: 0.,
        }
    }

    /// One skinned vertex without pose correctives, which never reach the feet.
    pub(crate) fn skin_point(&self, frame: &Frame, i: usize) -> Point {
        let (v, row) = (self.vertices[i], &self.skin()[i]);
        row.joints
            .iter()
            .zip(&row.weights)
            .take_while(|(_, w)| **w > 0.)
            .fold([0.; 3], |sum, (&j, &w)| {
                add(sum, mul(frame.transform(self, usize::from(j), v), w))
            })
    }

    pub fn skin_frame(&self, frame: &Frame) -> Result<Vec<Point>> {
        frame.check(self)?;
        let surface = self.envelope_bind(self.envelope_weights(frame));
        Ok(surface
            .iter()
            .zip(self.skin())
            .map(|(&v, row)| {
                let mut result = [0.; 3];
                for (&j, &w) in row.joints.iter().zip(&row.weights) {
                    if w == 0. {
                        break;
                    }
                    result = add(result, mul(frame.transform(self, j as usize, v), w));
                }
                result
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, POSES, parse};
    #[test]
    fn the_pelvis_turns_drops_and_tilts_over_still_feet() {
        for desc in [EXAMPLE_ADULT, EXAMPLE_CHILD, "26y woman 165cm 60kg"] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let at = |edits: &[&str]| {
                let mut p = Pose::preset("stand").unwrap();
                for e in edits {
                    p.edit(e).unwrap();
                }
                b.pose(&p).unwrap()
            };
            let stand = at(&[]);
            let gap = |f: &Frame, k: usize| f.heads()[2][k] - f.heads()[22][k];
            let width = gap(&stand, 0);
            let sin = 10_f64.to_radians().sin();
            // Turning left takes the left hip back. Listing takes it down.
            let turned = gap(&at(&["pelvis_turn=10"]), 1) - gap(&stand, 1);
            let listed = gap(&at(&["pelvis_list=10"]), 2) - gap(&stand, 2);
            assert!((turned - width * sin).abs() < 1e-3, "{desc} {turned}");
            assert!((listed + width * sin).abs() < 1e-3, "{desc} {listed}");
            // Opposite angles are mirror images.
            for key in ["pelvis_turn", "pelvis_list"] {
                let [a, b] = ["12", "-12"].map(|v| at(&[&format!("{key}={v}")]));
                for (i, j) in [(2, 22), (4, 24), (6, 26)] {
                    let (p, q) = (
                        sub(a.heads()[i], a.heads()[0]),
                        sub(b.heads()[j], b.heads()[0]),
                    );
                    assert!(
                        length(sub(p, [-q[0], q[1], q[2]])) < 1e-3,
                        "{desc} {key} {i}"
                    );
                }
            }
            // The hips are measured from the pelvis. Flexing them with it keeps the legs still.
            let bowed = at(&["pelvis=20", "hip=20"]);
            for i in [2, 4, 6, 22, 24, 26] {
                let (now, was) = (bowed.heads()[i], stand.heads()[i]);
                let ankle = if i < 20 { 6 } else { 26 };
                let moved = sub(
                    sub(now, bowed.heads()[ankle]),
                    sub(was, stand.heads()[ankle]),
                );
                assert!(length(moved) < 1e-4, "{desc} {i} {moved:?}");
            }
            assert!(bowed.heads()[100][1] < stand.heads()[100][1] - 0.05);
        }
        let mut p = Pose::default();
        assert_eq!(p.set("pelvis_turn", 31.).unwrap_err().code, "joint_limit");
    }

    #[test]
    fn shared_stations_stay_connected_across_regional_warps() {
        for desc in [
            EXAMPLE_ADULT,
            EXAMPLE_CHILD,
            "26y woman 165cm 60kg",
            "8y boy 128cm 26kg",
        ] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let rest = b.bind_frame();
            assert_eq!(b.index("neck").unwrap(), 100);
            assert_eq!(b.index("left.eye").unwrap(), 105);
            assert_eq!(
                rest.landmark(&b, "right.ear").unwrap_err().code,
                "unknown_joint"
            );
            assert_eq!(
                b.joints
                    .iter()
                    .map(|j| &j.name)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
                JOINTS
            );
            for key in [
                "hip", "knee", "ankle", "toes", "shoulder", "elbow", "wrist", "index", "eye",
            ] {
                let left = rest.landmark(&b, &format!("left.{key}")).unwrap();
                let right = rest.landmark(&b, &format!("right.{key}")).unwrap();
                assert_eq!(
                    (left.side, right.side),
                    (Some(Side::Left), Some(Side::Right))
                );
                assert!(left.head_m[0] > 0. && right.head_m[0] < 0.);
            }
            for sites in FOOT_STATIONS {
                assert!(sites.iter().all(|&i| rest.heads[i][2] < rest.heads[0][2]));
            }
            for pose in POSES {
                let f = b.pose(&Pose::preset(pose).unwrap()).unwrap();
                let mut shared = 0;
                for (i, src) in b.basis.joints.iter().enumerate().skip(1) {
                    let parent = src.parent.unwrap();
                    assert!(parent < i);
                    let point = f.landmark(&b, &src.name).unwrap();
                    let offset = point.local_translation_m;
                    assert!(
                        dist(
                            point.head_m,
                            add(f.heads[parent], rot(f.world[parent], offset))
                        ) < 1e-11
                    );
                    if b.basis.joints[parent].tail_m == src.head_m {
                        shared += 1;
                        let tip = f.landmark(&b, &b.joints[parent].name).unwrap().tail_m;
                        assert!(dist(tip, point.head_m) < 1e-11, "{pose} {}", point.name);
                    }
                }
                assert_eq!(shared, 75);
            }
        }
    }
    #[test]
    fn the_clavicle_joins_without_a_jump_in_speed() {
        let h = 1e-6;
        for i in 0..1700 {
            let e = f64::from(i) * 0.1;
            let (value, slope) = collar(e);
            let (next, after) = collar(e + h);
            assert!((next - value - slope * h).abs() < 1e-12 && (after - slope).abs() < 1e-6);
            // It stays close to a plain share of the elevation past 32 degrees.
            assert!((value - ((e - 32.) * 0.28).max(0.)).abs() < 0.85);
        }
    }
    #[test]
    fn rest_and_constraints() {
        for desc in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
            let b = Body::fit(&parse(desc).unwrap()).unwrap();
            let rest = b.bind_frame();
            assert!(
                b.skin_frame(&rest)
                    .unwrap()
                    .iter()
                    .zip(b.vertices())
                    .all(|(&a, &b)| dist(a, b) < 1e-12)
            );
            for pose in POSES {
                let f = b.pose(&Pose::preset(pose).unwrap()).unwrap();
                for (i, j) in b.joints().iter().enumerate() {
                    if let Some(parent) = j.parent {
                        assert!(
                            (dist(f.heads[parent], f.heads[i])
                                - dist(b.joints[parent].head_m, j.head_m))
                            .abs()
                                < 1e-11
                        );
                    }
                }
                assert!(
                    b.skin_frame(&f)
                        .unwrap()
                        .iter()
                        .flatten()
                        .all(|x| x.is_finite())
                );
            }
            let squat = b.pose(&Pose::preset("squat").unwrap()).unwrap();
            assert!(squat.heads[2][2] < rest.heads[2][2] && squat.heads[2][1] > rest.heads[2][1]);
            assert!(squat.heads[4][1] < rest.heads[4][1]);
            assert!(
                squat
                    .contact_drift_m(&b)
                    .unwrap()
                    .into_iter()
                    .all(|d| d < 0.002)
            );
            let mut p = Pose::preset("stand").unwrap();
            let before = b.pose(&p).unwrap();
            p.set("left.elbow", 90.).unwrap();
            let after = b.pose(&p).unwrap();
            assert!(dist(after.heads[80], before.heads[80]) < 1e-10);
            assert!(after.heads[54][1] < before.heads[54][1]);
        }
    }
}
