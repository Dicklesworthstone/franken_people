//! A fitted person as a rigid tree for FrankenSim's articulated solver.
//!
//! Each of the fifteen mass segments becomes one link. The pelvis is the free root. Hips,
//! shoulders, wrists, neck and spine are ball joints. Elbows, knees and ankles are hinges with
//! the authored limits. In the zero pose every link frame lies along the body axes: +X left,
//! -Y forward, +Z up. Both sides use metres, kilograms, seconds and radians.
//!
//! Three hinges in a row would carry the limits of a ball joint too, but two of their axes
//! line up when a thigh is raised to 90 degrees or an arm is held out sideways. The solver
//! could then not move a seated person. The limits of the ball joints are therefore listed in
//! [`Coordinate`] and are not enforced by the solver.
use franken_people::{
    Body, Error, Frame, MassModel, Point, Pose, Result, Segment, Side, Support, controls,
};
use fs_ga::{Mat3, Quat, Se3, So3, So3Tangent, Vec3};
use fs_mbd::articulated::{
    ArticulatedModel, BaseState, JointKind, JointLimits, JointModel, Link, SpatialInertia,
    forward_kinematics,
};
use serde::Serialize;

mod clip;
mod cross;
mod fall;
mod limbs;
mod passive;
pub use clip::Gap;
pub use cross::{Comparison, Left, Moment};
pub use fall::{Fall, Instant, Plan, QUALIFICATION, Reach, Start, loose_stand};
pub use passive::{SOURCES, Source};

/// Segment, parent segment, the rig joint that carries it, and its controls. The first control
/// locates the pivot. A hinge has one control.
type Part = (
    &'static str,
    Option<&'static str>,
    &'static str,
    &'static [&'static str],
);
const PARTS: [Part; 9] = [
    (
        "pelvis",
        None,
        "pelvis",
        &["pelvis", "pelvis_list", "pelvis_turn"],
    ),
    (
        "torso",
        Some("pelvis"),
        "spine05",
        &["spine", "lean", "twist"],
    ),
    ("head", Some("torso"), "head", &["neck", "gaze"]),
    (
        "upper_arm",
        Some("torso"),
        "upperarm01",
        &["shoulder", "abduct", "arm_twist"],
    ),
    ("forearm", Some("upper_arm"), "lowerarm01", &["elbow"]),
    (
        "hand",
        Some("forearm"),
        "wrist",
        &["wrist", "deviation", "pronate"],
    ),
    (
        "thigh",
        Some("pelvis"),
        "upperleg01",
        &["hip", "hip_out", "turnout"],
    ),
    ("shank", Some("thigh"), "lowerleg01", &["knee"]),
    ("foot", Some("shank"), "foot", &["ankle"]),
];

/// One control that the solver model keeps.
#[derive(Debug, Clone, Serialize)]
pub struct Coordinate {
    pub control: String,
    pub link: String,
    /// The link turns about this axis when the control grows. Body axes, zero pose.
    pub axis: Point,
    /// Turn of the link per turn of the control. The upper spine takes the rest of a bend.
    pub gain: f64,
    pub min_rad: f64,
    pub max_rad: f64,
    /// The solver refuses positions outside the limits. Otherwise they are only listed here.
    pub enforced: bool,
}

/// How far one link is from the segment of the rig that it stands for.
#[derive(Debug, Clone, Serialize)]
pub struct Lumping {
    pub link: String,
    /// Between both centres of mass.
    pub offset_m: f64,
    pub turn_rad: f64,
}

/// Total mass, centre of mass, and inertia about the origin of the world.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Whole {
    pub mass_kg: f64,
    pub com_m: Point,
    pub inertia_kg_m2: [[f64; 3]; 3],
}

impl Whole {
    /// Largest difference in mass, centre and inertia.
    pub fn gap(&self, other: &Self) -> [f64; 3] {
        let worst = |a: &[f64], b: &[f64]| {
            a.iter()
                .zip(b)
                .map(|(a, b)| (a - b).abs())
                .fold(0., f64::max)
        };
        [
            (self.mass_kg - other.mass_kg).abs(),
            worst(&self.com_m, &other.com_m),
            worst(
                self.inertia_kg_m2.as_flattened(),
                other.inertia_kg_m2.as_flattened(),
            ),
        ]
    }
}

struct Bone {
    carrier: usize,
    parent: Option<usize>,
    /// Orientation of the carrier in the zero pose.
    zero: So3,
    /// Origin of the link in the zero pose.
    pivot: Point,
    segment: Segment,
}

/// The solver model of one person, and the map from posed frames to its positions.
pub struct Person<'a> {
    body: &'a Body,
    /// The rig in the zero pose.
    rest: Frame,
    bones: Vec<Bone>,
    pub model: ArticulatedModel,
    pub kept: Vec<Coordinate>,
    /// Controls that move no link. Their mass rides on the link they belong to.
    pub dropped: Vec<&'static str>,
}

fn refused(e: impl std::fmt::Display) -> Error {
    Error::new(
        "solver_refused",
        format!("FrankenSim refused the articulated model: {e}"),
        "Check the pose and the mass of every segment.",
    )
}

fn vec3(p: Point) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

fn point(v: Vec3) -> Point {
    [v.x, v.y, v.z]
}

fn so3([x, y, z, w]: [f64; 4]) -> Result<So3> {
    let n = (x * x + y * y + z * z + w * w).sqrt();
    So3::try_from_quat(Quat {
        w: w / n,
        x: x / n,
        y: y / n,
        z: z / n,
    })
    .map_err(refused)
}

fn turn(frame: &Frame, joint: usize) -> Result<So3> {
    let q = frame
        .orientation(joint)
        .ok_or_else(|| refused("missing joint"))?;
    so3(q)
}

fn compose(a: So3, b: So3) -> Result<So3> {
    a.compose(b).map_err(refused)
}

/// Move a tensor from local axes to the axes that `r` turns them into.
fn rotated(r: So3, m: [[f64; 3]; 3]) -> Mat3 {
    let r = r.matrix();
    r.compose(Mat3 {
        m: std::array::from_fn(|k| m[k / 3][k % 3]),
    })
    .compose(r.transpose())
}

fn key(name: &str, side: Option<Side>) -> String {
    side.map_or_else(|| name.into(), |s| format!("{}.{name}", s.name()))
}

fn posed(body: &Body, control: Option<(&str, f64)>) -> Result<Frame> {
    let mut pose = Pose {
        support: Support::Free,
        ..Pose::default()
    };
    if let Some((name, degrees)) = control {
        pose.set(name, degrees)?;
    }
    body.pose(&pose)
}

impl<'a> Person<'a> {
    pub fn new(body: &'a Body, mass: &MassModel) -> Result<Self> {
        let rest = posed(body, None)?;
        let mut bones: Vec<Bone> = Vec::with_capacity(mass.segments.len());
        let mut pivots: Vec<Point> = Vec::new();
        let (mut links, mut kept) = (Vec::new(), Vec::new());
        for segment in &mass.segments {
            let side = segment.side;
            let &(_, above, joint, names) = PARTS
                .iter()
                .find(|p| p.0 == segment.name)
                .ok_or_else(|| refused(format!("no link for the segment {}", segment.name)))?;
            let carrier =
                body.index(&side.map_or(joint.into(), |s| format!("{joint}.{}", s.suffix())))?;
            let parent = above.map(|name| {
                // The torso and the pelvis have no side.
                bones
                    .iter()
                    .position(|b| {
                        b.segment.name == name
                            && (b.segment.side == side || b.segment.side.is_none())
                    })
                    .expect("segments list parents first")
            });
            let zero = turn(&rest, carrier)?;
            let mut axes = Vec::new();
            for name in names {
                let control = key(name, side);
                let frame = posed(body, Some((&control, 10.)))?;
                let v = compose(turn(&frame, carrier)?, zero.inverse())?
                    .log()
                    .angular;
                let angle = v.norm();
                let limit = controls()
                    .iter()
                    .find(|c| c.name == control)
                    .ok_or_else(|| refused(format!("no control named {control}")))?;
                axes.push(v.scale(1. / angle));
                kept.push(Coordinate {
                    link: segment.key(),
                    axis: point(v.scale(1. / angle)),
                    gain: angle / 10_f64.to_radians(),
                    min_rad: limit.min_deg.to_radians(),
                    max_rad: limit.max_deg.to_radians(),
                    enforced: names.len() == 1,
                    control,
                });
            }
            let pivot = match parent {
                None => rest.heads()[carrier],
                Some(p) => pivot(body, &rest, &key(names[0], side), carrier, bones[p].carrier)?,
            };
            let joint = match (parent, axes.as_slice()) {
                (None, _) => JointModel::free(),
                (_, [axis]) => {
                    let c = kept.last().expect("a hinge has a control");
                    // Neither a top speed nor a strength is known, so neither is limited.
                    let limits = JointLimits::new(c.min_rad, c.max_rad, f64::MAX, f64::MAX)
                        .map_err(refused)?;
                    JointModel::revolute(*axis, Some(limits)).map_err(refused)?
                }
                _ => JointModel::ball(),
            };
            let bone = Bone {
                carrier,
                parent,
                zero,
                pivot,
                segment: segment.clone(),
            };
            let from = parent.map_or([0.; 3], |p| pivots[p]);
            // The free root starts at the origin. Its position places the pelvis.
            let offset = if parent.is_some() {
                vec3(pivot) - vec3(from)
            } else {
                Vec3::new(0., 0., 0.)
            };
            let inertia = SpatialInertia::new(
                segment.mass_kg,
                centre(body, &rest, &bone)? - vec3(pivot),
                rotated(zero, segment.inertia_kg_m2),
            )
            .map_err(refused)?;
            links.push(Link::new(
                segment.key(),
                parent,
                Se3::from_parts(So3::identity(), offset).map_err(refused)?,
                joint,
                inertia,
            ));
            pivots.push(pivot);
            bones.push(bone);
        }
        let dropped = controls()
            .iter()
            .map(|c| c.name.as_str())
            .filter(|name| !kept.iter().any(|k| k.control == *name))
            .collect();
        Ok(Self {
            body,
            rest,
            bones,
            model: ArticulatedModel::new(links).map_err(refused)?,
            kept,
            dropped,
        })
    }

    /// Solver positions for a posed frame: the pelvis in metres with its quaternion, then the
    /// joints in link order. Every ball joint takes the exact direction of its segment.
    pub fn position(&self, frame: &Frame) -> Result<Vec<f64>> {
        let mut out = Vec::with_capacity(self.model.qpos_count());
        let mut world: Vec<So3> = Vec::with_capacity(self.bones.len());
        for (bone, link) in self.bones.iter().zip(self.model.links()) {
            let target = compose(turn(frame, bone.carrier)?, bone.zero.inverse())?;
            let above = bone.parent.map_or_else(So3::identity, |p| world[p]);
            let local = compose(above.inverse(), target)?;
            let q = *local.as_quat();
            match link.joint().kind() {
                JointKind::Revolute => {
                    let axis = link.joint().motion_subspace().angular;
                    let along = q.x * axis.x + q.y * axis.y + q.z * axis.z;
                    let mut angle = 2. * along.atan2(q.w);
                    if angle > std::f64::consts::PI {
                        angle -= std::f64::consts::TAU;
                    }
                    // Rounding must not carry a straight knee past its stop.
                    if let Some(l) = link.joint().limits() {
                        let inside = angle.clamp(l.lower(), l.upper());
                        if (inside - angle).abs() < 1e-9 {
                            angle = inside;
                        }
                    }
                    out.push(angle);
                    let hinge = So3::exp(So3Tangent::new(axis.scale(angle))).map_err(refused)?;
                    world.push(compose(above, hinge)?);
                }
                kind => {
                    if kind == JointKind::Free {
                        out.extend(frame.heads()[bone.carrier]);
                    }
                    out.extend([q.w, q.x, q.y, q.z]);
                    world.push(target);
                }
            }
        }
        Ok(out)
    }

    /// The solver's own placement of every link against the posed rig.
    pub fn lumping(&self, frame: &Frame) -> Result<Vec<Lumping>> {
        let placed = self.placed(frame)?;
        self.bones
            .iter()
            .zip(self.model.links().iter().zip(placed))
            .map(|(bone, (link, at))| {
                let com = at
                    .transform_point(link.inertia().center_of_mass())
                    .map_err(refused)?;
                let target = compose(turn(frame, bone.carrier)?, bone.zero.inverse())?;
                Ok(Lumping {
                    link: link.name().into(),
                    offset_m: (com - centre(self.body, frame, bone)?).norm(),
                    turn_rad: compose(at.rotation().inverse(), target)?
                        .log()
                        .angular
                        .norm(),
                })
            })
            .collect()
    }

    fn placed(&self, frame: &Frame) -> Result<Vec<Se3>> {
        Ok(forward_kinematics(
            &self.model,
            BaseState::stationary(Se3::identity()),
            &self.position(frame)?,
            &vec![0.; self.model.dof_count()],
        )
        .map_err(refused)?
        .world_from_link)
    }

    /// The whole person as the solver's links hold it.
    pub fn solver_whole(&self, frame: &Frame) -> Result<Whole> {
        self.model
            .links()
            .iter()
            .zip(self.placed(frame)?)
            .map(|(link, at)| {
                let i = link.inertia();
                let com = at.transform_point(i.center_of_mass()).map_err(refused)?;
                let m = i.inertia_com().m;
                let local = std::array::from_fn(|r| std::array::from_fn(|c| m[3 * r + c]));
                Ok((i.mass(), com, rotated(at.rotation(), local)))
            })
            .collect::<Result<Vec<_>>>()
            .map(total)
    }

    /// The same person as the rig's segments hold it, without the solver.
    pub fn rig_whole(&self, frame: &Frame) -> Result<Whole> {
        self.bones
            .iter()
            .map(|bone| {
                let r = turn(frame, bone.carrier)?;
                Ok((
                    bone.segment.mass_kg,
                    centre(self.body, frame, bone)?,
                    rotated(r, bone.segment.inertia_kg_m2),
                ))
            })
            .collect::<Result<Vec<_>>>()
            .map(total)
    }
}

/// Where the first control turns a link. The spine and the neck share a bend between several
/// joints. Their mean, weighted by the share of each, moves the link correctly to first order.
fn pivot(body: &Body, rest: &Frame, control: &str, carrier: usize, above: usize) -> Result<Point> {
    let frame = posed(body, Some((control, 1.)))?;
    let local = |f: &Frame, i: usize| {
        f.local_orientation(i)
            .ok_or_else(|| refused("missing joint"))
            .and_then(so3)
    };
    let (mut sum, mut weight) = (Vec3::new(0., 0., 0.), 0.);
    let mut at = Some(carrier);
    while let Some(i) = at.filter(|&i| i != above) {
        let angle = compose(local(&frame, i)?, local(rest, i)?.inverse())?
            .log()
            .angular
            .norm();
        sum = sum + vec3(rest.heads()[i]).scale(angle);
        weight += angle;
        at = body.joints()[i].parent;
    }
    Ok(point(sum.scale(1. / weight)))
}

/// Centre of mass of a segment in a posed frame of the rig.
fn centre(body: &Body, frame: &Frame, bone: &Bone) -> Result<Vec3> {
    let arm = vec3(bone.segment.com_m) - vec3(body.joints()[bone.carrier].head_m);
    let r = turn(frame, bone.carrier)?;
    Ok(vec3(frame.heads()[bone.carrier]) + r.rotate(arm).map_err(refused)?)
}

fn total(parts: Vec<(f64, Vec3, Mat3)>) -> Whole {
    let mass_kg: f64 = parts.iter().map(|p| p.0).sum();
    let first = parts
        .iter()
        .fold(Vec3::new(0., 0., 0.), |s, p| s + p.1.scale(p.0));
    let mut inertia_kg_m2 = [[0.; 3]; 3];
    for (m, c, own) in &parts {
        let (c, d) = (point(*c), c.dot(*c));
        for (r, row) in inertia_kg_m2.iter_mut().enumerate() {
            for (k, x) in row.iter_mut().enumerate() {
                let same = if r == k { d } else { 0. };
                *x += own.m[3 * r + k] + m * (same - c[r] * c[k]);
            }
        }
    }
    Whole {
        mass_kg,
        com_m: point(first.scale(1. / mass_kg)),
        inertia_kg_m2,
    }
}
