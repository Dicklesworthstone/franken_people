//! A person under gravity: dropped, let go while standing, or held up at the joints.
//!
//! FrankenSim moves the links and solves rigid contact with dry friction against level ground
//! at z = 0. This module supplies what the solver does not know: where the skin can touch the
//! ground, what relaxed tissue does at a joint, and where the range of a joint ends.
//!
//! Tissue and stops enter as an implicit midpoint rule. With step h, damping c and stiffness k,
//! a joint gets the extra inertia `h/2 c + h^2/4 k`. A stiff stop on a light hand then stays
//! stable, and a linear spring neither makes nor loses energy.
use crate::{
    Coordinate, Person, compose,
    limbs::{Limbs, Meeting},
    passive, point, refused, vec3,
};
use franken_people::{Error, GRAVITY_M_S2, Point, Pose, Result};
use fs_contact::{
    frictional_multicontact::{FrictionalContactWorkspace, warmstart::WarmstartState},
    manifold_cache::{ContactManifoldCache, FrictionBound, ManifoldKey},
};
use fs_ga::{Se3, So3, So3Tangent, Vec3, Wrench};
use fs_mbd::{
    articulated::{
        ArticulatedModel, BaseState, JointKind, Link, forward_kinematics, integrate_pos,
        workspace::ArticulatedWorkspace,
    },
    moreau_jean::{
        MoreauJeanConfig, MoreauJeanError, PenetrationStabilization, PersistentArticulatedContact,
        step_articulated_moreau_jean,
    },
};
use serde::Serialize;
use std::collections::VecDeque;

/// Travels with every exported clip and report.
pub const QUALIFICATION: &str = "Rigid links, rigid ground and relaxed joints with average \
    published stiffness. Flesh does not yield, and limbs meet as round bars inside the skin. \
    Impact numbers are not injury predictions.";
/// Dry skin on a dry floor or on skin. Chosen, because no measurement of a whole body was found.
const FRICTION: f64 = 0.5;
/// Skin closer to the ground than this carries load.
const TOUCH_M: f64 = 2e-4;
/// The contact points stand for the skin of their link to this distance.
const FIT_M: f64 = 8e-4;
const PER_LINK: usize = 4;
/// Points per link and share of the friction, from the full task to one that always has exactly
/// one answer. Four points under a rigid link carry more unknowns than the link can settle, and
/// with friction a foot that is about to lift can have two valid answers. FrankenSim refuses both.
const EASIER: [(usize, f64); 8] = [
    (PER_LINK, 1.),
    (3, 1.),
    (2, 1.),
    (1, 1.),
    (PER_LINK, 0.7),
    (1, 0.7),
    (PER_LINK, 0.3),
    (PER_LINK, 0.),
];
/// A step that sinks deeper or gains more is halved, up to this often.
const SINK_M: f64 = 1e-3;
const GAIN_J: f64 = 0.02;
const HALVINGS: u32 = 4;
/// The push of an impact is averaged over this time.
const IMPACT_S: f64 = 0.01;
/// Share of a depth beyond half a millimetre that one step takes back. This gives links no speed,
/// but lifting the body is where the small gains of energy come from.
const LIFT: f64 = 0.2;
/// Room for contacts between limbs, next to those with the ground.
const MEETINGS: usize = 16;
/// Skin of the same link within this height of its lowest point may share the load.
const SHARE_M: f64 = 2e-3;
/// Points closer than this share one patch of skin.
const PATCH_M: f64 = 0.01;
/// Holds the head upright on the neck, because the rig cannot tilt it sideways.
const TILT_NM: f64 = 200.;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Start {
    /// Relaxed, let go with the feet above the ground.
    Drop,
    /// Relaxed, let go while standing.
    Slump,
    /// Ankles, knees, hips, trunk and neck pull back to the starting pose.
    Stand,
}

#[derive(Debug, Clone, Copy)]
pub struct Plan {
    pub start: Start,
    pub seconds: f64,
    pub step_s: f64,
    /// Added to the height of the starting pose.
    pub height_m: f64,
    pub fps: u32,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            start: Start::Slump,
            seconds: 2.5,
            step_s: 1e-3,
            height_m: 0.,
            fps: 24,
        }
    }
}

/// The whole person at one time.
#[derive(Debug, Clone, Serialize)]
pub struct Instant {
    pub time_s: f64,
    pub com_m: Point,
    pub momentum_kg_m_s: Point,
    pub kinetic_j: f64,
    /// Weight times the height of the centre of mass.
    pub height_j: f64,
    /// Held by stretched tissue, stops and supports.
    pub strain_j: f64,
    /// Mean push of the ground since the last entry, over body weight.
    pub push: f64,
    /// Depth of the lowest contact point since the last entry.
    pub deepest_mm: f64,
    /// Skin points that carried load in the last step.
    pub contacts: usize,
}

impl Instant {
    pub fn energy_j(&self) -> f64 {
        self.kinetic_j + self.height_j + self.strain_j
    }
}

/// The standing preset with the knees just out of their stop and the feet flat.
pub fn loose_stand() -> Result<Pose> {
    let mut pose = Pose::preset("stand")?;
    for side in ["left", "right"] {
        for (control, deg) in [("hip", 2.5), ("knee", 5.), ("ankle", 2.5)] {
            pose.angles_deg.insert(format!("{side}.{control}"), deg);
        }
    }
    Ok(pose)
}

/// How close a joint came to the end of its range.
#[derive(Debug, Clone, Serialize)]
pub struct Reach {
    pub link: String,
    /// One at the end of the range.
    pub most: f64,
    /// Push of the stop, summed over time.
    pub stop_n_m_s: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Fall {
    pub start: Start,
    pub step_s: f64,
    /// First time at which the ground pushes.
    pub landing_s: Option<f64>,
    /// Largest push of the ground over body weight, as a mean over 10 ms. A shorter time would say
    /// nothing, because rigid contact does not spread an impact over time.
    pub peak_push: f64,
    /// Deepest contact point in the ground, and of one limb in another.
    pub deepest_mm: f64,
    pub deepest_overlap_mm: f64,
    /// Largest gain of energy in one step, and the largest rise above the start.
    pub worst_gain_j: f64,
    pub rise_j: f64,
    /// Steps, or parts of steps, that the contact solver settled only with fewer points per link,
    /// and those that also needed less friction.
    pub eased_steps: usize,
    pub slick_steps: usize,
    pub joints: Vec<Reach>,
    pub instants: Vec<Instant>,
    pub qualification: &'static str,
    /// Solver positions at every instant.
    #[serde(skip)]
    pub positions: Vec<Vec<f64>>,
}

struct Part {
    axis: Vec3,
    /// Turn of the link per turn of the control.
    gain: f64,
    tissue: passive::Tissue,
}

/// One joint with its tissue.
struct Hold {
    parts: Vec<Part>,
    damping: f64,
    stop_j: f64,
    lo: [f64; 3],
    hi: [f64; 3],
    /// Pull back to the starting pose: rotation, stiffness and damping.
    support: Option<(So3, f64, f64)>,
}

/// Torque in the axes of the child, energy, stiffness, damping, and use of the range.
struct Effort {
    torque: Vec3,
    joules: f64,
    stiffness: f64,
    damping: f64,
    stop: f64,
    used: f64,
}

const ZERO: Vec3 = Vec3 {
    x: 0.,
    y: 0.,
    z: 0.,
};

impl Hold {
    /// The turn `q` of the joint, and its velocity in the axes of the child.
    fn effort(&self, q: So3, spin: Vec3) -> Result<Effort> {
        let phi = q.log().angular;
        let (mut slope, mut joules, mut stiffness) = (ZERO, 0., 0_f64);
        let mut c = [0.; 3];
        for (c, part) in c.iter_mut().zip(&self.parts) {
            *c = phi.dot(part.axis);
            let (moment, energy, k) = part.tissue.at(*c / part.gain);
            slope = slope - part.axis.scale(moment / part.gain);
            joules += energy;
            stiffness = stiffness.max(k / (part.gain * part.gain));
        }
        // Distance to the end of the range, the share of it in use, and the way inwards.
        let (left, used, inwards) = if let [hinge] = self.parts.as_slice() {
            let (low, high) = (c[0] - self.lo[0], self.hi[0] - c[0]);
            let middle = 0.5 * (self.lo[0] + self.hi[0]);
            let toward = if low < high { 1. } else { -1. };
            (
                low.min(high),
                (c[0] - middle).abs() / (self.hi[0] - middle),
                hinge.axis.scale(toward),
            )
        } else {
            let (left, g) = passive::room(c, self.lo, self.hi);
            let n = c.iter().map(|x| x * x).sum::<f64>().sqrt();
            let way = self
                .parts
                .iter()
                .zip(g)
                .fold(ZERO, |sum, (p, g)| sum + p.axis.scale(g));
            (left, n / (n + left), way)
        };
        let (push, energy, k) = passive::band(left, self.stop_j);
        slope = slope - inwards.scale(push);
        joules += energy;
        let mut torque = if self.parts.len() == 1 {
            slope.scale(-1.)
        } else {
            passive::torque(phi, slope)
        };
        let mut damping = self.damping;
        torque = torque - spin.scale(damping);
        if k > 0. {
            let n = inwards.norm();
            stiffness += k * n * n;
            let way = inwards.scale(1. / n);
            let c = passive::dull(k);
            torque = torque - way.scale(c * way.dot(spin));
            damping += c;
        }
        if let [nod, turn] = self.parts.as_slice() {
            // The sine of the tilt, and how it changes as the head turns about its own axes.
            let sine = q.rotate(nod.axis).map_err(refused)?.dot(turn.axis);
            let back = q.inverse().rotate(turn.axis).map_err(refused)?;
            torque = torque - nod.axis.cross(back).scale(TILT_NM * sine);
            joules += 0.5 * TILT_NM * sine * sine;
            stiffness += TILT_NM;
        }
        if let Some((target, k, c)) = self.support {
            let off = compose(target.inverse(), q)?.log().angular;
            torque = torque - off.scale(k) - spin.scale(c);
            joules += 0.5 * k * off.dot(off);
            stiffness += k;
            damping += c;
        }
        Ok(Effort {
            torque,
            joules,
            stiffness,
            damping,
            stop: push,
            used,
        })
    }
}

/// Points on the skin of every link, relative to the origin of the link.
struct Skin(Vec<Vec<Vec3>>);

/// Evenly spread directions.
fn directions(count: u32) -> Vec<Vec3> {
    let golden = std::f64::consts::PI * (3. - 5_f64.sqrt());
    (0..count)
        .map(|i| {
            let z = 1. - f64::from(2 * i + 1) / f64::from(count);
            let r = (1. - z * z).sqrt();
            let a = golden * f64::from(i);
            Vec3::new(r * a.cos(), r * a.sin(), z)
        })
        .collect()
}

/// The first item with the largest value, if any value is above `floor`.
fn largest(values: impl Iterator<Item = f64>, floor: f64) -> Option<(usize, f64)> {
    values.enumerate().fold(None, |best, (i, x)| {
        (x > best.map_or(floor, |b: (usize, f64)| b.1))
            .then_some((i, x))
            .or(best)
    })
}

impl Person<'_> {
    /// The link of every skin vertex: the one that carries the joint with its largest weight.
    pub fn skin_links(&self) -> Vec<usize> {
        let joints = self.body.joints();
        let owner = |mut j: usize| {
            loop {
                if let Some(b) = self.bones.iter().position(|b| b.carrier == j) {
                    return b;
                }
                match joints[j].parent {
                    Some(up) => j = up,
                    None => return 0,
                }
            }
        };
        let owners: Vec<usize> = (0..joints.len()).map(owner).collect();
        self.body
            .skin()
            .iter()
            .map(|row| {
                let (heavy, _) =
                    largest(row.weights.iter().copied(), 0.).expect("a vertex has weights");
                owners[usize::from(row.joints[heavy])]
            })
            .collect()
    }

    /// The skin of every link in the zero pose, from the origin of the link.
    pub fn link_skin(&self) -> Result<Vec<Vec<Point>>> {
        let mut skin = vec![Vec::new(); self.bones.len()];
        for (p, link) in self
            .body
            .skin_frame(&self.rest)?
            .iter()
            .zip(self.skin_links())
        {
            skin[link].push(point(vec3(*p) - vec3(self.bones[link].pivot)));
        }
        Ok(skin)
    }
}

impl Skin {
    /// Adds points until their hull lies within `FIT_M` of the skin in every direction tried.
    fn new(person: &Person) -> Result<Self> {
        let ways = directions(600);
        let hull = |all: &Vec<Point>| {
            let all: Vec<Vec3> = all.iter().map(|p| vec3(*p)).collect();
            let far: Vec<(usize, f64)> = ways
                .iter()
                .filter_map(|w| largest(all.iter().map(|p| p.dot(*w)), f64::NEG_INFINITY))
                .collect();
            let mut reach = vec![f64::NEG_INFINITY; far.len()];
            let mut kept = Vec::new();
            while let Some((k, _)) = largest(far.iter().zip(&reach).map(|(f, r)| f.1 - r), FIT_M) {
                let p = all[far[k].0];
                kept.push(p);
                for (r, w) in reach.iter_mut().zip(&ways) {
                    *r = r.max(p.dot(*w));
                }
            }
            kept
        };
        Ok(Self(person.link_skin()?.iter().map(hull).collect()))
    }

    /// Up to `most` points of a link: the lowest one, then those that spread the load most.
    fn touching(&self, link: usize, at: &Se3, most: usize) -> Vec<(usize, Vec3, Vec3)> {
        let near: Vec<(usize, Vec3, Vec3)> = self.0[link]
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let w = at.transform_point(*p).ok()?;
                (w.z <= TOUCH_M).then_some((i, *p, w))
            })
            .collect();
        let Some((low, _)) = largest(near.iter().map(|p| -p.2.z), f64::NEG_INFINITY) else {
            return near;
        };
        let mut out = vec![near[low]];
        while out.len() < most {
            let apart = near.iter().map(|p| {
                if p.2.z > near[low].2.z + SHARE_M {
                    return 0.;
                }
                out.iter()
                    .map(|o| (o.2.x - p.2.x).hypot(o.2.y - p.2.y))
                    .fold(f64::INFINITY, f64::min)
            });
            match largest(apart, PATCH_M) {
                Some((i, _)) => out.push(near[i]),
                None => break,
            }
        }
        out
    }
}

#[derive(Clone)]
struct State {
    q: Vec<f64>,
    v: Vec<f64>,
    cache: ContactManifoldCache,
    warm: WarmstartState,
    joules: f64,
}

struct Step {
    state: State,
    push_n_s: f64,
    deepest: f64,
    /// Depth of one limb in another.
    overlap: f64,
    contacts: usize,
    /// Parts settled with fewer points per link, and with less friction.
    eased: usize,
    slick: usize,
}

/// Everything that stays the same during a run.
struct World {
    links: Vec<Link>,
    model: ArticulatedModel,
    holds: Vec<Hold>,
    skin: Skin,
    limbs: Limbs,
    /// First position and first velocity of every link.
    first: Vec<(usize, usize)>,
    mass: f64,
}

fn still() -> BaseState {
    BaseState::stationary(Se3::identity())
}

/// Stiffness and damping that hold a standing person up, in Nm/rad and N m s/rad. The ankles
/// alone must exceed weight times height, about 700 Nm/rad for an adult.
fn support(link: &str) -> Option<(f64, f64)> {
    match link {
        "torso" => Some((2500., 120.)),
        "head" => Some((60., 3.)),
        "thigh" => Some((1500., 80.)),
        "shank" => Some((1200., 50.)),
        "foot" => Some((900., 60.)),
        _ => None,
    }
}

/// Turn of a joint, read from its positions.
fn rotation(link: &Link, q: &[f64]) -> Result<So3> {
    match link.joint().kind() {
        JointKind::Revolute => So3::exp(So3Tangent::new(
            link.joint().motion_subspace().angular.scale(q[0]),
        )),
        JointKind::Free => So3::try_from_quat(passive::quat(&q[3..7])),
        _ => So3::try_from_quat(passive::quat(&q[..4])),
    }
    .map_err(refused)
}

fn last(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(_, n)| n)
}

impl World {
    fn new(person: &Person, supported: bool, q: &[f64]) -> Result<Self> {
        let (mut holds, mut first, mut links) = (Vec::new(), Vec::new(), Vec::new());
        let (mut nq, mut nv) = (0, 0);
        for link in person.model.links() {
            let joint = link.joint();
            first.push((nq, nv));
            let of: Vec<&Coordinate> = person
                .kept
                .iter()
                .filter(|c| c.link == link.name() && joint.kind() != JointKind::Free)
                .collect();
            let end = |i: usize, f: fn(&Coordinate) -> f64| of.get(i).map_or(0., |c| f(c) * c.gain);
            let name = last(link.name());
            let (damping, stop_j) = passive::damping_and_stop(name);
            let support = match support(name).filter(|_| supported) {
                Some((k, c)) => Some((rotation(link, &q[nq..])?, k, c)),
                None => None,
            };
            holds.push(Hold {
                parts: of
                    .iter()
                    .map(|c| Part {
                        axis: vec3(c.axis),
                        gain: c.gain,
                        tissue: passive::tissue(last(&c.control)),
                    })
                    .collect(),
                damping,
                stop_j,
                lo: std::array::from_fn(|i| end(i, |c| c.min_rad)),
                hi: std::array::from_fn(|i| end(i, |c| c.max_rad)),
                support,
            });
            // The stops of this module replace the solver's refusal at a limit.
            links.push(rejoined(link, joint.with_limits(None).map_err(refused)?));
            nq += joint.qpos_count();
            nv += joint.dof_count();
        }
        let model = ArticulatedModel::new(links.clone()).map_err(refused)?;
        let at = forward_kinematics(&model, still(), q, &vec![0.; nv]).map_err(refused)?;
        Ok(Self {
            mass: links.iter().map(|l| l.inertia().mass()).sum(),
            limbs: Limbs::new(person, &at.world_from_link)?,
            model,
            links,
            holds,
            skin: Skin::new(person)?,
            first,
        })
    }

    /// Tissue, stops and supports at one state. The free root has none.
    fn efforts(&self, q: &[f64], v: &[f64]) -> Result<Vec<Option<Effort>>> {
        self.links
            .iter()
            .zip(&self.holds)
            .zip(&self.first)
            .map(|((link, hold), &(iq, iv))| {
                let spin = match link.joint().kind() {
                    JointKind::Free => return Ok(None),
                    JointKind::Revolute => link.joint().motion_subspace().angular.scale(v[iv]),
                    _ => Vec3::new(v[iv], v[iv + 1], v[iv + 2]),
                };
                hold.effort(rotation(link, &q[iq..])?, spin).map(Some)
            })
            .collect()
    }

    /// One step, or nothing when the contact solver refuses it.
    fn advance(&self, s: &State, h: f64, points: usize, friction: f64) -> Result<Option<Step>> {
        let middle = integrate_pos(&self.model, &s.q, &s.v, 0.5 * h).map_err(refused)?;
        let mut force = vec![0.; s.v.len()];
        let mut links = self.links.clone();
        let efforts = self.efforts(&middle, &s.v)?;
        for ((effort, &(_, iv)), link) in efforts.into_iter().zip(&self.first).zip(&mut links) {
            let Some(e) = effort else { continue };
            let joint = link.joint();
            if joint.kind() == JointKind::Revolute {
                force[iv] = e.torque.dot(joint.motion_subspace().angular);
            } else {
                force[iv..iv + 3].copy_from_slice(&point(e.torque));
            }
            let extra = 0.5 * h * e.damping + 0.25 * h * h * e.stiffness;
            *link = rejoined(link, joint.with_armature(extra).map_err(refused)?);
        }
        let model = ArticulatedModel::new(links).map_err(refused)?;
        let (mut deepest, mut overlap, mut grounded) = (0_f64, 0_f64, 0);
        let most = PER_LINK * self.links.len() + MEETINGS;
        let out = step_articulated_moreau_jean(
            &model,
            still(),
            &s.q,
            &s.v,
            &force,
            &vec![Wrench::default(); self.links.len()],
            Vec3::new(0., 0., -GRAVITY_M_S2),
            h,
            MoreauJeanConfig {
                stabilization: PenetrationStabilization::SplitImpulse {
                    erp: LIFT,
                    slop_m: 5e-4,
                    max_correction_mps: 2.,
                    max_penetration_m: 0.05,
                },
                ..MoreauJeanConfig::for_contact_budget(most)
            },
            &s.cache,
            &s.warm,
            &mut ArticulatedWorkspace::new(&model),
            &mut FrictionalContactWorkspace::with_contact_capacity(most).map_err(refused)?,
            |poses| {
                let mut found = Vec::new();
                for (link, at) in poses.iter().enumerate() {
                    for (i, local, world) in self.skin.touching(link, at, points) {
                        deepest = deepest.max(-world.z);
                        found.push(contact(link, i, local, world, friction));
                    }
                }
                grounded = found.len();
                for m in self.limbs.meetings(poses, TOUCH_M)? {
                    overlap = overlap.max(-m.gap);
                    found.push(between(&m, friction));
                }
                Ok::<_, Error>(found)
            },
            || false,
        );
        let out = match out {
            Ok(out) => out,
            Err(MoreauJeanError::Contact(_)) => return Ok(None),
            Err(e) => return Err(refused(e)),
        };
        let pushes = out.receipt.impulses_local[..grounded].iter().map(|p| p[0]);
        let mut state = State {
            q: out.q_after,
            v: out.qd_after,
            cache: out.next_manifold_cache,
            warm: out.next_warmstart,
            joules: 0.,
        };
        // Where the step ends counts too. The next one could not undo it.
        let (after, sunk) = self.instant(0., &state)?;
        state.joules = after.energy_j();
        Ok(Some(Step {
            contacts: pushes.clone().filter(|p| *p > 0.).count(),
            push_n_s: pushes.sum(),
            deepest: deepest.max(sunk[0]),
            overlap: overlap.max(sunk[1]),
            eased: 0,
            slick: 0,
            state,
        }))
    }

    /// One step in full, or with the first of the easier tasks that the solver can settle.
    fn settle(&self, now: &State, h: f64) -> Result<Option<Step>> {
        for (points, friction) in EASIER {
            if let Some(mut step) = self.advance(now, h, points, friction * FRICTION)? {
                step.eased = usize::from(points < PER_LINK);
                step.slick = usize::from(friction < 1.);
                return Ok(Some(step));
            }
        }
        Ok(None)
    }

    /// One step of the plan. A step that sinks into the ground, gains energy or finds no answer
    /// is taken again as two halves.
    fn cover(&self, now: &State, h: f64, halvings: u32) -> Result<Step> {
        let whole = self.settle(now, h)?;
        if let Some(step) = whole {
            let gain = step.state.joules - now.joules;
            if halvings == 0 || (step.deepest.max(step.overlap) < SINK_M && gain < GAIN_J) {
                return Ok(step);
            }
        } else if halvings == 0 {
            return Err(refused(
                "the contact solver found no answer, even without friction",
            ));
        }
        let one = self.cover(now, 0.5 * h, halvings - 1)?;
        let two = self.cover(&one.state, 0.5 * h, halvings - 1)?;
        Ok(Step {
            push_n_s: one.push_n_s + two.push_n_s,
            deepest: one.deepest.max(two.deepest),
            overlap: one.overlap.max(two.overlap),
            eased: one.eased + two.eased,
            slick: one.slick + two.slick,
            ..two
        })
    }

    /// Height of the lowest contact point.
    fn lowest(&self, at: &[Se3]) -> Result<f64> {
        let mut low = f64::INFINITY;
        for (points, at) in self.skin.0.iter().zip(at) {
            for p in points {
                low = low.min(at.transform_point(*p).map_err(refused)?.z);
            }
        }
        Ok(low)
    }

    /// Bends straight hinges until they are free of their stop, and puts the lowest skin back at
    /// its height. A straight knee would otherwise start with a loaded stop.
    fn unlock(&self, q: &mut [f64]) -> Result<()> {
        let low = |q: &[f64]| -> Result<f64> {
            let speed = vec![0.; self.model.dof_count()];
            let at = forward_kinematics(&self.model, still(), q, &speed).map_err(refused)?;
            self.lowest(&at.world_from_link)
        };
        let height = low(q)?;
        for (hold, &(i, _)) in self.holds.iter().zip(&self.first) {
            if hold.parts.len() == 1 {
                let free = passive::BAND_RAD;
                q[i] = q[i].clamp(hold.lo[0] + free, hold.hi[0] - free);
            }
        }
        q[2] += height - low(q)?;
        Ok(())
    }

    /// Energy, momentum and centre of mass of one state, and how deep the skin is in the ground
    /// and one limb in another.
    fn instant(&self, time_s: f64, s: &State) -> Result<(Instant, [f64; 2])> {
        let at = forward_kinematics(&self.model, still(), &s.q, &s.v).map_err(refused)?;
        let (mut com, mut momentum, mut kinetic) = (ZERO, ZERO, 0.);
        for ((link, pose), twist) in self
            .links
            .iter()
            .zip(&at.world_from_link)
            .zip(&at.body_twist)
        {
            let i = link.inertia();
            let c = i.center_of_mass();
            let speed = twist.linear + twist.angular.cross(c);
            let (m, w) = (i.inertia_com().m, point(twist.angular));
            let spin: f64 = (0..9).map(|k| w[k / 3] * m[k] * w[k % 3]).sum();
            kinetic += 0.5 * (i.mass() * speed.dot(speed) + spin);
            com = com + pose.transform_point(c).map_err(refused)?.scale(i.mass());
            let speed = pose.rotation().rotate(speed).map_err(refused)?;
            momentum = momentum + speed.scale(i.mass());
        }
        let com = com.scale(1. / self.mass);
        let strain = self.efforts(&s.q, &s.v)?;
        let limbs = self.limbs.meetings(&at.world_from_link, 0.)?;
        let sunk = [
            -self.lowest(&at.world_from_link)?,
            limbs.iter().fold(0., |deep: f64, m| deep.max(-m.gap)),
        ];
        let instant = Instant {
            time_s,
            com_m: point(com),
            momentum_kg_m_s: point(momentum),
            kinetic_j: kinetic,
            height_j: self.mass * GRAVITY_M_S2 * com.z,
            strain_j: strain.iter().flatten().map(|e| e.joules).sum(),
            push: 0.,
            deepest_mm: 0.,
            contacts: 0,
        };
        Ok((instant, sunk))
    }
}

/// The same link on another joint.
fn rejoined(link: &Link, joint: fs_mbd::articulated::JointModel) -> Link {
    Link::new(
        link.name().to_owned(),
        link.parent(),
        link.parent_from_child_zero(),
        joint,
        link.inertia(),
    )
}

fn contact(
    link: usize,
    i: usize,
    local: Vec3,
    world: Vec3,
    mu: f64,
) -> PersistentArticulatedContact {
    PersistentArticulatedContact {
        id: ((link as u64) << 32) | i as u64,
        key: ManifoldKey::new(link as u64 + 1, 0, i as u64),
        link_a: link,
        point_link_a: local,
        link_b: None,
        env_point_world: Vec3::new(world.x, world.y, 0.),
        env_velocity_world: ZERO,
        surface_velocity_tangent: [0.; 3],
        normal_world: Vec3::new(0., 0., 1.),
        tangent1_world: Vec3::new(1., 0., 0.),
        signed_gap_m: world.z,
        activation_tolerance_m: TOUCH_M,
        friction: FrictionBound::Circular { mu },
        restitution: 0.,
    }
}

/// One limb against another.
fn between(m: &Meeting, mu: f64) -> PersistentArticulatedContact {
    let [a, b] = m.links;
    let [i, j] = m.bars;
    // Any direction across the normal will do.
    let side = if m.normal.x.abs() < 0.7 {
        Vec3::new(1., 0., 0.)
    } else {
        Vec3::new(0., 1., 0.)
    };
    let along = side - m.normal.scale(side.dot(m.normal));
    PersistentArticulatedContact {
        id: 1 << 63 | (i as u64) << 32 | j as u64,
        key: ManifoldKey::new(a as u64 + 1, b as u64 + 1, ((i as u64) << 32) | j as u64),
        link_a: a,
        point_link_a: m.local[0],
        link_b: Some((b, m.local[1])),
        env_point_world: ZERO,
        env_velocity_world: ZERO,
        surface_velocity_tangent: [0.; 3],
        normal_world: m.normal,
        tangent1_world: along.scale(1. / along.norm()),
        signed_gap_m: m.gap,
        activation_tolerance_m: TOUCH_M,
        friction: FrictionBound::Circular { mu },
        restitution: 0.,
    }
}

impl Person<'_> {
    /// Let gravity act on a person who starts at rest in a pose.
    pub fn fall(&self, pose: &Pose, plan: Plan) -> Result<Fall> {
        let mut q = self.position(&self.body.pose(pose)?)?;
        q[2] += plan.height_m;
        World::new(self, false, &q)?.unlock(&mut q)?;
        let world = World::new(self, plan.start == Start::Stand, &q)?;
        let mut now = State {
            v: vec![0.; self.model.dof_count()],
            q,
            cache: ContactManifoldCache::default(),
            warm: WarmstartState::new(),
            joules: 0.,
        };
        let weight = world.mass * GRAVITY_M_S2;
        let (first, _) = world.instant(0., &now)?;
        let start_j = first.energy_j();
        now.joules = start_j;
        let reach = |l: &Link| Reach {
            link: l.name().to_owned(),
            most: 0.,
            stop_n_m_s: 0.,
        };
        let mut fall = Fall {
            start: plan.start,
            step_s: plan.step_s,
            landing_s: None,
            peak_push: 0.,
            deepest_mm: 0.,
            deepest_overlap_mm: 0.,
            worst_gain_j: 0.,
            rise_j: 0.,
            eased_steps: 0,
            slick_steps: 0,
            joints: world.links.iter().skip(1).map(reach).collect(),
            instants: vec![first],
            qualification: QUALIFICATION,
            positions: vec![now.q.clone()],
        };
        let steps = (plan.seconds / plan.step_s).round() as usize;
        let window = (IMPACT_S / plan.step_s).round().max(1.) as usize;
        let mut recent = VecDeque::with_capacity(window + 1);
        let (mut pushed, mut since, mut deep, mut energy) = (0., 0., 0_f64, start_j);
        for n in 1..=steps {
            let step = world.cover(&now, plan.step_s, HALVINGS)?;
            now = step.state;
            let time_s = n as f64 * plan.step_s;
            pushed += step.push_n_s;
            since += plan.step_s;
            deep = deep.max(1e3 * step.deepest);
            if step.push_n_s > 0. {
                fall.landing_s.get_or_insert(time_s);
            }
            fall.eased_steps += step.eased;
            fall.slick_steps += step.slick;
            recent.push_back(step.push_n_s);
            if recent.len() > window {
                recent.pop_front();
            }
            let mean = recent.iter().sum::<f64>() / (window as f64 * plan.step_s);
            fall.peak_push = fall.peak_push.max(mean / weight);
            fall.deepest_mm = fall.deepest_mm.max(deep);
            fall.deepest_overlap_mm = fall.deepest_overlap_mm.max(1e3 * step.overlap);
            let efforts = world.efforts(&now.q, &now.v)?;
            for (reach, e) in fall.joints.iter_mut().zip(efforts.iter().flatten()) {
                reach.most = reach.most.max(e.used);
                reach.stop_n_m_s += e.stop * plan.step_s;
            }
            let (mut instant, _) = world.instant(time_s, &now)?;
            fall.worst_gain_j = fall.worst_gain_j.max(instant.energy_j() - energy);
            energy = instant.energy_j();
            fall.rise_j = fall.rise_j.max(energy - start_j);
            if time_s * f64::from(plan.fps) + 1e-9 >= fall.instants.len() as f64 || n == steps {
                instant.push = pushed / since / weight;
                instant.deepest_mm = deep;
                instant.contacts = step.contacts;
                (pushed, since, deep) = (0., 0., 0.);
                fall.instants.push(instant);
                fall.positions.push(now.q.clone());
            }
        }
        Ok(fall)
    }
}
