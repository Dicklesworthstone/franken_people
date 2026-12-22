//! The same motion through `Body::loads` and through FrankenSim's inverse dynamics.
//!
//! The solver runs twice. Once every joint may also slide, so the fifteen links follow the
//! segments of the rig exactly and only the arithmetic and the differentiation can differ.
//! Once it uses the plain model of [`Person`], which shows what its missing joints cost.
//! Both runs get the push on each foot that `loads` reports.
use crate::{Person, compose, point, refused, turn, vec3};
use franken_people::{
    Carry, Clip, Easing, Frame, GRAVITY_M_S2, LoadReport, LoadSample, Point, Result, Side, Site,
};
use fs_ga::{Mat3, Se3, So3, Vec3, Wrench};
use fs_mbd::articulated::{
    ArticulatedModel, BaseState, JointModel, Link, SpatialInertia, differentiate_pos,
    forward_kinematics, inverse_dynamics,
};
use serde::Serialize;

/// Time step of `loads` for a smooth clip.
const STEP_S: f64 = 0.001;
/// Mass of a sliding stage in kg. The solver refuses links without mass.
const STAGE_KG: f64 = 1e-9;
const AXES: [Point; 3] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
/// Joint of `loads`, the link that hangs from it, and the rig joint it takes the moment about.
const JOINTS: [(&str, &str, &str); 14] = [
    ("neck", "head", "neck01"),
    ("waist", "torso", "spine03"),
    ("left.shoulder", "left.upper_arm", "upperarm01.L"),
    ("left.elbow", "left.forearm", "lowerarm01.L"),
    ("left.wrist", "left.hand", "wrist.L"),
    ("right.shoulder", "right.upper_arm", "upperarm01.R"),
    ("right.elbow", "right.forearm", "lowerarm01.R"),
    ("right.wrist", "right.hand", "wrist.R"),
    ("left.hip", "left.thigh", "upperleg01.L"),
    ("left.knee", "left.shank", "lowerleg01.L"),
    ("left.ankle", "left.foot", "foot.L"),
    ("right.hip", "right.thigh", "upperleg01.R"),
    ("right.knee", "right.shank", "lowerleg01.R"),
    ("right.ankle", "right.foot", "foot.R"),
];

/// Moment from the parent on the part below a joint, in world axes, at its peak.
#[derive(Debug, Clone, Serialize)]
pub struct Moment {
    pub joint: String,
    pub time_s: f64,
    /// Only one contact carries this limb, so no split between the feet is assumed.
    pub unique: bool,
    pub ours_nm: Point,
    /// FrankenSim on the motion of the rig.
    pub solver_nm: Point,
    /// FrankenSim on the fifteen links of the plain model.
    pub plain_nm: Point,
}

impl Moment {
    /// Distance from our value, over the size of our value.
    pub fn gap(&self, other: Point) -> f64 {
        (vec3(self.ours_nm) - vec3(other)).norm() / vec3(self.ours_nm).norm()
    }
}

/// What is left at the pelvis when the ground pushes as `loads` says. Zero when both agree.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Left {
    pub time_s: f64,
    /// Over body weight.
    pub force: f64,
    /// Shift of the centre of pressure that would remove the moment about the level axes.
    pub shift_m: f64,
    pub twist_nm: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Comparison {
    pub moments: Vec<Moment>,
    pub solver: Vec<Left>,
    pub plain: Vec<Left>,
    /// Largest twist about the vertical that the ground supplies to one foot.
    pub peak_twist_nm: f64,
}

/// Force and moment through one joint, about the origin of its link, in world axes.
struct Through {
    origin: Vec3,
    force: Vec3,
    moment: Vec3,
}

impl Through {
    fn about(&self, at: Vec3) -> Vec3 {
        self.moment + (self.origin - at).cross(self.force)
    }
}

/// Tensor of a point mass about the origin of `d`.
fn point_mass(kg: f64, d: Vec3) -> Mat3 {
    let p = point(d);
    let square = d.dot(d);
    Mat3 {
        m: std::array::from_fn(|k| {
            let (r, c) = (k / 3, k % 3);
            kg * (if r == c { square } else { 0. } - p[r] * p[c])
        }),
    }
}

/// Inverse dynamics at the middle of three positions, `step` seconds apart. Each ground entry
/// is a link, the force on it and the moment about the origin of the world.
fn solve(
    model: &ArticulatedModel,
    q: &[Vec<f64>; 3],
    step: f64,
    ground: &[(usize, Vec3, Vec3)],
) -> Result<Vec<Through>> {
    let rate = |a: usize, b: usize| differentiate_pos(model, &q[a], &q[b], step).map_err(refused);
    let pairs: Vec<(f64, f64)> = rate(0, 1)?.into_iter().zip(rate(1, 2)?).collect();
    let velocity: Vec<f64> = pairs.iter().map(|(a, b)| 0.5 * (a + b)).collect();
    let change: Vec<f64> = pairs.iter().map(|(a, b)| (b - a) / step).collect();
    let still = BaseState::stationary(Se3::identity());
    let at = forward_kinematics(model, still, &q[1], &velocity)
        .map_err(refused)?
        .world_from_link;
    let mut push = vec![Wrench::default(); at.len()];
    for &(link, force, moment) in ground {
        let back = at[link].rotation().inverse();
        let own = moment - at[link].translation().cross(force);
        push[link] = Wrench::new(
            back.rotate(own).map_err(refused)?,
            back.rotate(force).map_err(refused)?,
        );
    }
    let down = Vec3::new(0., 0., -GRAVITY_M_S2);
    inverse_dynamics(model, still, &q[1], &velocity, &change, down, &push)
        .map_err(refused)?
        .body_wrench
        .iter()
        .zip(&at)
        .map(|(w, at)| {
            Ok(Through {
                origin: at.translation(),
                force: at.rotation().rotate(w.force).map_err(refused)?,
                moment: at.rotation().rotate(w.torque).map_err(refused)?,
            })
        })
        .collect()
}

/// What the ground did not explain at the root, about the centre of pressure.
fn left(root: &Through, s: &LoadSample, weight: f64) -> Left {
    let p = s.center_of_pressure_m.unwrap_or_default();
    let m = root.about(Vec3::new(p[0], p[1], 0.));
    Left {
        time_s: s.time_s,
        force: root.force.norm() / weight,
        shift_m: m.x.hypot(m.y) / weight,
        twist_nm: m.z.abs(),
    }
}

impl Person<'_> {
    /// Add a point mass at the palm to the hand that holds it.
    pub fn carry(&mut self, carried: &[Carry]) -> Result<()> {
        for c in carried {
            let i = self.link(&format!("{}.hand", c.side.name()))?;
            let old = self.model.links()[i].inertia();
            let palm =
                vec3(self.body.hand_m(&self.rest, c.side, Site::Palm)?) - vec3(self.bones[i].pivot);
            let mass = old.mass() + c.mass_kg;
            let com =
                (old.center_of_mass().scale(old.mass()) + palm.scale(c.mass_kg)).scale(1. / mass);
            let own = old.inertia_com();
            let hand = point_mass(old.mass(), old.center_of_mass() - com);
            let load = point_mass(c.mass_kg, palm - com);
            let inertia = Mat3 {
                m: std::array::from_fn(|k| own.m[k] + hand.m[k] + load.m[k]),
            };
            let inertia = SpatialInertia::new(mass, com, inertia).map_err(refused)?;
            self.model.set_link_inertia(i, inertia).map_err(refused)?;
        }
        Ok(())
    }

    pub(crate) fn link(&self, name: &str) -> Result<usize> {
        self.model
            .links()
            .iter()
            .position(|l| l.name() == name)
            .ok_or_else(|| refused(format!("no link named {name}")))
    }

    /// The same links, each on three sliding stages and a ball joint, and where the fifteen
    /// segments sit among them.
    fn sliding(&self) -> Result<(ArticulatedModel, Vec<usize>)> {
        let speck = Mat3 {
            m: std::array::from_fn(|k| if k % 4 == 0 { STAGE_KG } else { 0. }),
        };
        let speck = SpatialInertia::new(STAGE_KG, Vec3::new(0., 0., 0.), speck).map_err(refused)?;
        let mut links = Vec::new();
        let mut places: Vec<usize> = Vec::new();
        for link in self.model.links() {
            if let Some(parent) = link.parent() {
                let mut above = places[parent];
                let mut from = link.parent_from_child_zero();
                for (k, axis) in AXES.into_iter().enumerate() {
                    let joint = JointModel::prismatic(vec3(axis), None).map_err(refused)?;
                    let name = format!("{}.slide{k}", link.name());
                    links.push(Link::new(name, Some(above), from, joint, speck));
                    above = links.len() - 1;
                    from = Se3::identity();
                }
                let ball = JointModel::ball();
                places.push(links.len());
                links.push(Link::new(
                    link.name(),
                    Some(above),
                    from,
                    ball,
                    link.inertia(),
                ));
            } else {
                places.push(links.len());
                links.push(link.clone());
            }
        }
        Ok((ArticulatedModel::new(links).map_err(refused)?, places))
    }

    /// Positions of the sliding model that put every segment exactly where the rig has it.
    fn slid(&self, frame: &Frame) -> Result<Vec<f64>> {
        let mut out = Vec::new();
        let mut placed: Vec<(So3, Vec3)> = Vec::new();
        for (bone, link) in self.bones.iter().zip(self.model.links()) {
            let r = compose(turn(frame, bone.carrier)?, bone.zero.inverse())?;
            let arm = vec3(bone.pivot) - vec3(self.rest.heads()[bone.carrier]);
            let origin = vec3(frame.heads()[bone.carrier]) + r.rotate(arm).map_err(refused)?;
            let mut local = r;
            if let Some(p) = bone.parent {
                let (above, from) = placed[p];
                let back = above.inverse();
                let zero = link.parent_from_child_zero().translation();
                out.extend(point(back.rotate(origin - from).map_err(refused)? - zero));
                local = compose(back, r)?;
            } else {
                out.extend(point(origin));
            }
            let q = local.as_quat();
            out.extend([q.w, q.x, q.y, q.z]);
            placed.push((r, origin));
        }
        Ok(out)
    }

    /// Run one clip through `loads` and through the solver.
    pub fn compare(
        &self,
        clip: &Clip,
        fps: u32,
        carried: &[Carry],
    ) -> Result<(LoadReport, Comparison)> {
        let ours = self.body.loads(clip, fps, carried, || Ok(()))?;
        let end = clip.keys.last().map_or(0., |k| k.time_s);
        let step = if clip.easing == Easing::Linear {
            end / (clip.keys.len() - 1) as f64
        } else {
            2. * STEP_S
        };
        let (sliding, places) = self.sliding()?;
        let feet = [self.link("left.foot")?, self.link("right.foot")?];
        let mass = ours.body_mass_kg + carried.iter().map(|c| c.mass_kg).sum::<f64>();
        let weight = mass * GRAVITY_M_S2;
        let mut out = Comparison {
            moments: Vec::new(),
            solver: Vec::new(),
            plain: Vec::new(),
            peak_twist_nm: 0.,
        };
        for s in &ours.history {
            // `loads` keeps its stencil inside the clip in the same way.
            let middle = s.time_s.clamp(step, end - step);
            let frame = |t: f64| self.body.pose(&clip.pose_at(self.body, t.clamp(0., end))?);
            let frames = [frame(middle - step)?, frame(middle)?, frame(middle + step)?];
            let [a, b, c] = &frames;
            let mut push = Vec::new();
            for f in &s.feet {
                let force = vec3(f.force_n);
                let moment = Vec3::new(f.point_m[0], f.point_m[1], 0.).cross(force);
                push.push((
                    feet[usize::from(f.side == Side::Right)],
                    force,
                    moment + Vec3::new(0., 0., f.twist_nm),
                ));
                out.peak_twist_nm = out.peak_twist_nm.max(f.twist_nm.abs());
            }
            let q = [self.position(a)?, self.position(b)?, self.position(c)?];
            let plain = solve(&self.model, &q, step, &push)?;
            for p in &mut push {
                p.0 = places[p.0];
            }
            let q = [self.slid(a)?, self.slid(b)?, self.slid(c)?];
            let exact = solve(&sliding, &q, step, &push)?;
            out.solver.push(left(&exact[0], s, weight));
            out.plain.push(left(&plain[0], s, weight));
            for j in ours.joints.iter().filter(|j| j.time_s == s.time_s) {
                let &(_, name, about) = JOINTS
                    .iter()
                    .find(|k| k.0 == j.joint)
                    .ok_or_else(|| refused(format!("no link for the joint {}", j.joint)))?;
                let (i, about) = (self.link(name)?, self.body.index(about)?);
                // The plain model has neither vertebra. Both spots ride on its torso. All other
                // joints lie at the origin of their own link.
                let host = if name == "head" {
                    self.link("torso")?
                } else {
                    i
                };
                let bone = &self.bones[host];
                let r = compose(turn(b, bone.carrier)?, bone.zero.inverse())?;
                let arm = vec3(self.rest.heads()[about]) - vec3(bone.pivot);
                let spot = plain[host].origin + r.rotate(arm).map_err(refused)?;
                out.moments.push(Moment {
                    joint: j.joint.clone(),
                    time_s: j.time_s,
                    unique: j.determinate,
                    ours_nm: j.moment_nm,
                    solver_nm: point(exact[places[i]].about(vec3(b.heads()[about]))),
                    plain_nm: point(plain[i].about(spot)),
                });
            }
        }
        Ok((ours, out))
    }
}
