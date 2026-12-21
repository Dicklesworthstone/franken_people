//! Forward kinematics on fitted head offsets. Local rest axes are parallel to model axes.
use crate::{Body, Error, JOINTS, Point, Pose, Result, Support, math::*};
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
}

/// A compact pose, without generating the surface. Use Body::skin_frame to evaluate vertices.
#[derive(Debug, Clone)]
pub struct Frame {
    pub(crate) body_id: String,
    pub(crate) local: Vec<Q>,
    pub(crate) world: Vec<Q>,
    pub(crate) heads: Vec<Point>,
    pub(crate) shift: Point,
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

/// Ankle and the five toe bases on each side. These are kinematic proxies.
pub(crate) const FOOT_STATIONS: [[usize; 6]; 2] = [[6, 7, 9, 12, 15, 18], [26, 27, 29, 32, 35, 38]];

fn inverse(mut q: Q) -> Q {
    *q.conjugate()
}
fn product(qs: &[Q]) -> Q {
    qs.iter().copied().fold(Q::identity(), compose)
}

impl Body {
    pub fn bind_frame(&self) -> Frame {
        Frame {
            body_id: self.person.id.clone(),
            local: vec![Q::identity(); JOINTS],
            world: vec![Q::identity(); JOINTS],
            heads: self.joints.iter().map(|b| b.head_m).collect(),
            shift: [0.; 3],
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
        let mut local = vec![Q::identity(); JOINTS];
        for (i, share) in [(41, 0.26), (42, 0.23), (43, 0.21), (44, 0.18), (47, 0.12)] {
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
            local[hip + 4] = axis(X, -dorsiflexion);
            for toe in [5, 7, 10, 13, 16] {
                local[hip + toe] = axis(X, -a("toes"));
            }
            self.arm(p, side, &mut local);
            let eye = self.index(&format!("eye.{}", side.suffix()))?;
            local[eye] = product(&[axis(Z, p.angle("eyes")), axis(X, -p.angle("eyes_up"))]);
        }
        Ok(self.forward(local, p.support, p.translation_m))
    }

    fn arm(&self, p: &Pose, side: Side, q: &mut [Q]) {
        let s = side.sign();
        let base = if side == Side::Left { 50 } else { 76 };
        let at = |i: usize| self.joints[base + i].head_m;
        let prefix = side.name();
        let a = |key: &str| p.angle(&format!("{prefix}.{key}"));
        // Remove the measured bind abduction and pre-flexion from each subject first.
        let lower = arc(sub(at(2), at(0)), DOWN);
        let straight = compose(arc(rot(lower, sub(at(4), at(2))), DOWN), lower);
        let lift = a("shoulder");
        let lateral = a("abduct");
        let elevation = lift.max(0.).hypot(lateral.max(0.));
        let assist = ((elevation - 32.) * 0.28).clamp(0., 39.);
        let collar = axis(Y, -s * assist);
        q[base - 2] = collar;
        let upper = product(&[
            axis(X, -lift),
            axis(Y, -s * lateral),
            axis(Z, s * a("arm_twist")),
        ]);
        q[base] = product(&[inverse(collar), upper, lower]);
        let elbow = axis(X, -a("elbow"));
        let pronation = axis(DOWN, s * a("pronate"));
        let half = axis(DOWN, s * a("pronate") * 0.5);
        q[base + 2] = product(&[inverse(lower), elbow, half, straight]);
        q[base + 3] = product(&[inverse(straight), half, straight]);
        // The palm frame comes from the MCPs. The wrist follows the forearm at zero flexion.
        let palm_line = unit(sub(at(13), at(4)));
        let across = unit(sub(at(21), at(9)));
        let palm = unit(mul(cross(palm_line, across), -s));
        let radial = mul(across, -1.);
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
        for (i, name) in ["thumb", "index", "middle", "ring", "little"]
            .into_iter()
            .enumerate()
        {
            let first = 5 + 4 * i;
            for (k, segment) in ["mcp", "pip", "dip"].into_iter().enumerate() {
                let angle = p.effective_angle(&format!("{prefix}.{name}.{segment}"));
                // Flexion bends each thumb segment toward the palmar normal.
                // Driving it across the adjacent knuckles closes the first web
                // even when the fingers are relaxed.
                let direction = if i == 0 {
                    let seg = &self.joints[base + first + k];
                    sub(seg.tail_m, seg.head_m)
                } else {
                    palm_line
                };
                q[base + first + k] = axis(cross(direction, palm), angle);
            }
        }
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
            local,
            world,
            heads,
            shift,
        }
    }

    pub fn skin_frame(&self, frame: &Frame) -> Result<Vec<Point>> {
        frame.check(self)?;
        let surface = self.flexed_bind(self.flexion_weights(frame));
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
                assert_eq!(shared, 71);
            }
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
