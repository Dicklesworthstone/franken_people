//! Fit internal solids in the same coordinate system as the skin. The motion
//! of a rigid component comes from one joint. A ligament interpolates between
//! its two authored attachments. A muscle is rigid at each end and follows the
//! weights of the nearby skin in between, so a bent joint carries the belly with
//! the limb around it. A tendon starts in muscle, so only its far end is rigid.
use super::{
    Element, Mesh,
    column::{Collar, Column, Level, site, upward},
    limb::{Arms, Carrier},
};
use crate::shape::smooth;
use crate::{Body, Frame, Point, Result, Sex, basis::Region, math::*, skeleton::Skeleton};
use serde::Serialize;
use std::sync::{Arc, OnceLock};

pub const METHOD: &str = "frankenpeople.atlas.sculta/9";

/// Share of a muscle's length over which each end leaves its bone.
const ANCHOR: f64 = 0.2;
/// Skin farther than this from every part of a muscle does not steer it.
const REACH_M: f64 = 0.07;
/// Averaging radius that keeps weights smooth right under the skin.
const SOFT_M: f64 = 0.008;
const SAMPLES: usize = 1500;
/// Around each hip joint, bone and socket keep their drawn shape out to the first radius
/// and follow the fitted body beyond the second. Rest coordinates, in metres.
const HIP_M: [f64; 2] = [0.034, 0.072];

#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Binding {
    pub rest_m: Point,
    pub joints: [u8; 4],
    pub weights: [f64; 4],
    pub(super) calf: Option<Calf>,
    /// Radius, ulna, vertebrae and ribs move as one piece each, though not with any single joint.
    pub(super) carrier: Option<Arc<dyn Carrier>>,
    /// The bone on the other side of a disc, and how much of this point follows it.
    pub(super) upper: Option<(Arc<dyn Carrier>, f64)>,
}

/// Anterior shear of the calf belly as the thigh and calf approach.
/// A geometric posing field only. Both ends of the authored muscle
/// and its entire rest shape remain fixed.
#[derive(Clone, Copy, Debug)]
pub(super) struct Calf {
    knee: usize,
    pub(super) travel_m: f64,
}

impl Calf {
    pub(super) fn weight(self, frame: &Frame) -> f64 {
        let q = frame.local[self.knee];
        let terminal = crate::flexion::knee_weights((q.x * q.w.signum()).max(0.))[2];
        terminal * (2. - terminal)
    }
}
impl Binding {
    fn rigid(rest_m: Point, j: usize) -> Self {
        Self {
            rest_m,
            joints: [j as u8, 0, 0, 0],
            weights: [1., 0., 0., 0.],
            calf: None,
            carrier: None,
            upper: None,
        }
    }
    /// Weights of the bones that a mesh in a file names.
    pub(super) fn lanes(&self) -> [f64; 4] {
        (self.upper.as_ref()).map_or(self.weights, |&(_, share)| [1. - share, share, 0., 0.])
    }
    fn blend(a: Self, b: Self, t: f64) -> Self {
        if t <= 0. {
            return a;
        }
        if t >= 1. {
            return b;
        }
        let mut out = Self::rigid(mix(a.rest_m, b.rest_m, t), 0);
        out.weights = [0.; 4];
        let mut occupied = 0;
        for (m, f) in [(a, 1. - t), (b, t)] {
            for (j, w) in m.joints.into_iter().zip(m.weights) {
                if w <= 0. {
                    continue;
                }
                let i = out.joints[..occupied]
                    .iter()
                    .position(|&x| x == j)
                    .unwrap_or_else(|| {
                        let i = occupied;
                        if i < 4 {
                            out.joints[i] = j;
                            occupied += 1;
                        }
                        i
                    });
                if i < 4 {
                    out.weights[i] += f * w;
                }
            }
        }
        let total = out.weights.iter().sum::<f64>();
        out.weights = out.weights.map(|w| w / total);
        out
    }
    /// Keep the four largest shares of `total`, indexed by joint.
    fn strongest(rest_m: Point, total: &[(u8, f64)]) -> Self {
        let mut order: Vec<_> = total.iter().copied().filter(|v| v.1 > 1e-6).collect();
        order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        order.truncate(4);
        let sum: f64 = order.iter().map(|v| v.1).sum();
        let mut out = Self::rigid(rest_m, 0);
        out.weights = [0.; 4];
        for (i, (j, w)) in order.into_iter().enumerate() {
            out.joints[i] = j;
            out.weights[i] = w / sum;
        }
        out
    }
    pub(crate) fn at(&self, b: &Body, f: &Frame) -> Point {
        if let Some(bone) = &self.carrier {
            let by = |bone: &Arc<dyn Carrier>| {
                let (turn, shift) = bone.motion(f);
                add(rot(turn, self.rest_m), shift)
            };
            return match &self.upper {
                Some((above, share)) => mix(by(bone), by(above), *share),
                None => by(bone),
            };
        }
        let mut rest = self.rest_m;
        if let Some(calf) = self.calf {
            rest[1] -= calf.travel_m * calf.weight(f);
        }
        let mut p = [0.; 3];
        for (&j, &w) in self.joints.iter().zip(&self.weights) {
            if w > 0. {
                p = add(p, mul(f.transform(b, j as usize, rest), w));
            }
        }
        p
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct RegistrationReport {
    pub method: &'static str,
    pub body_id: String,
    pub qualification: &'static str,
    pub calibrated: bool,
    pub source_hip_spacing_m: f64,
    pub target_hip_spacing_m: f64,
    pub transfer_note: &'static str,
}

/// Skin around one muscle. Each sample's weights are shared out over the joints
/// the muscle passes. Skin that mostly moves with another limb is left out. Nearly all skin
/// high on the inner thigh moves a little with the other leg, and it has to count.
struct Sleeve {
    chain: Vec<u8>,
    skin: Vec<(Point, Vec<f64>)>,
}
impl Sleeve {
    fn new(b: &Body, first: u8, last: u8, rest: &[Point]) -> Self {
        let mut chain = vec![last];
        while chain[chain.len() - 1] != first {
            match b.joints[usize::from(chain[chain.len() - 1])].parent {
                Some(j) => chain.push(j as u8),
                None => break,
            }
        }
        chain.reverse();
        // Where each joint's weight goes. Joints above the chain count as its top.
        let place: Vec<Option<usize>> = (0..b.joints.len())
            .map(|j| {
                let mut at = Some(j);
                while let Some(k) = at {
                    if let Some(i) = chain.iter().position(|&c| usize::from(c) == k) {
                        let own =
                            k == j || i == chain.len() - 1 || Region::joint(j) == Region::Body;
                        return own.then_some(i);
                    }
                    at = b.joints[k].parent;
                }
                (Region::joint(j) == Region::Body).then_some(0)
            })
            .collect();
        let [low, high] = bounds(rest);
        let near: Vec<_> = b
            .vertices
            .iter()
            .zip(b.skin())
            .filter(|(p, row)| {
                (0..3).all(|k| (low[k] - REACH_M..=high[k] + REACH_M).contains(&p[k]))
                    && (row.joints.iter().zip(&row.weights))
                        .filter(|(j, _)| place[usize::from(**j)].is_none())
                        .map(|(_, w)| w)
                        .sum::<f64>()
                        <= 0.5
            })
            .collect();
        let skin = near
            .iter()
            .step_by(near.len().div_ceil(SAMPLES).max(1))
            .map(|(p, row)| {
                let mut share = vec![0.; chain.len()];
                for (&j, &w) in row.joints.iter().zip(&row.weights) {
                    if w > 0.
                        && let Some(i) = place[usize::from(j)]
                    {
                        share[i] += w;
                    }
                }
                let own: f64 = share.iter().sum();
                share.iter_mut().for_each(|s| *s /= own);
                (**p, share)
            })
            .collect();
        Self { chain, skin }
    }

    /// `along` runs from 0 at the first attachment to 1 at the last.
    fn bind(&self, p: Point, along: f64, origin: bool) -> Binding {
        let first = if origin {
            1. - smooth(along, 0., ANCHOR)
        } else {
            0.
        };
        let last = smooth(along, 1. - ANCHOR, 1.);
        let mut share = vec![0.; self.chain.len()];
        let mut total = 0.;
        for (q, row) in &self.skin {
            let d = sub(p, *q);
            let w = (dot(d, d) + SOFT_M * SOFT_M).powi(-2);
            total += w;
            for (s, r) in share.iter_mut().zip(row) {
                *s += w * r;
            }
        }
        let belly = (1. - first - last) / total;
        for s in &mut share {
            *s *= belly;
        }
        share[0] += first;
        share[self.chain.len() - 1] += last;
        let rows: Vec<_> = self.chain.iter().copied().zip(share).collect();
        Binding::strongest(p, &rows)
    }
}

/// Fitting stretches a limb by different amounts along and across it. A ball stretched that way
/// would grind in its socket, so the parts around a hip joint are scaled evenly instead.
struct Hip {
    rest: Point,
    fitted: Point,
    scale: f64,
}
impl Hip {
    fn new(body: &Body, joint: usize) -> Self {
        let (rest, fitted) = (body.basis.joints[joint].head_m, body.joints[joint].head_m);
        let r = HIP_M[0];
        let scale = (0..6)
            .map(|i| {
                let mut p = rest;
                p[i / 2] += if i % 2 == 0 { r } else { -r };
                dist(body.skeleton.place(Region::joint(joint), p), fitted) / (6. * r)
            })
            .sum();
        Self {
            rest,
            fitted,
            scale,
        }
    }
}

/// How far a woman's pelvis lies outside a man's at this point of the reference form. It is wider
/// below the sockets: between the spines, between the sitting bones and under the pubic arch.
fn outlet_m(p: Point) -> f64 {
    let [x, y, z] = p;
    // The change starts higher at the back, where the spines are. The sacrum keeps its shape,
    // and muscles are back on their usual path halfway down the thigh.
    let back = smooth(y, -0.020, 0.030);
    let low = smooth(z, 0.905 + 0.045 * back, 0.868 + 0.052 * back) * smooth(z, 0.70, 0.85);
    0.0105 * x.signum() * low * smooth(x.abs(), 0.003, 0.014) * smooth(y, 0.072, 0.055)
}

pub struct Registration<'b> {
    body: &'b Body,
    hips: [Hip; 2],
    female: f64,
    /// Asks for the skin around every bone of both arms, so only on demand.
    arms: OnceLock<Arms>,
    column: OnceLock<Arc<Column>>,
}

impl<'b> Registration<'b> {
    pub fn new(body: &'b Body) -> Self {
        Self {
            body,
            hips: [2, 22].map(|j| Hip::new(body, j)),
            female: f64::from(body.person.request.sex == Sex::Female)
                * smooth(body.person.request.age_years, 7., 18.),
            arms: OnceLock::new(),
            column: OnceLock::new(),
        }
    }

    /// Where a drawn point of a bone lies in the fitted body.
    pub(super) fn place(&self, p: Point, joint: u8) -> Point {
        self.fit(p, joint, Skeleton::place)
    }

    /// The same for a point in the belly of a muscle.
    fn flesh(&self, p: Point, joint: u8) -> Point {
        self.fit(p, joint, Skeleton::flesh)
    }

    fn fit(&self, p: Point, joint: u8, map: fn(&Skeleton, Region, Point) -> Point) -> Point {
        let mut wide = p;
        if joint == 0 {
            wide[0] += self.female * outlet_m(p);
        }
        let region = Region::joint(usize::from(joint));
        let mut out = map(&self.body.skeleton, region, wide);
        for hip in &self.hips {
            let from = sub(p, hip.rest);
            let near = smooth(length(from), HIP_M[1], HIP_M[0]);
            if near > 0. {
                out = mix(out, add(hip.fitted, mul(from, hip.scale)), near);
            }
        }
        out
    }

    pub fn report(&self) -> RegistrationReport {
        let b = self.body;
        let spacing = |j: &[crate::Joint]| dist(j[2].head_m, j[22].head_m);
        RegistrationReport {
            method: METHOD,
            body_id: b.person.id.clone(),
            qualification: if b.person.request.age_years < 18. {
                "unvalidated pediatric proportions"
            } else {
                "unvalidated adult proportions"
            },
            calibrated: false,
            source_hip_spacing_m: spacing(&b.basis.joints),
            target_hip_spacing_m: spacing(&b.joints),
            transfer_note: "Original geometric construction. Tissue properties, developmental stage, contact and injury are unverified.",
        }
    }

    pub fn bind(&self, part: &Element, mesh: &Mesh) -> Vec<Binding> {
        let mut rows = self.bind_rows(part, mesh);
        // Move whole transverse sections in the authored leg chart.
        // The shorter juvenile calf needs more travel relative to stature.
        if part.layer == "muscle"
            && matches!(
                part.concept.as_str(),
                "GASTROCNEMIUS_MEDIAL_HEAD" | "GASTROCNEMIUS_LATERAL_HEAD" | "SOLEUS"
            )
        {
            let knee = usize::from(part.span.map_or(part.main_joint, |(j, _)| j));
            let amount =
                (11. + 8. * (1. - self.body.shape.adult)) * self.body.person.height_m / 1800.;
            for (row, &[_, _, z]) in rows.iter_mut().zip(&mesh.vertices) {
                let travel_m = amount * smooth(z, 0.435, 0.386) * smooth(z, 0.282, 0.338);
                if travel_m > 0. {
                    row.calf = Some(Calf { knee, travel_m });
                }
            }
        }
        rows
    }

    fn column(&self) -> &Arc<Column> {
        (self.column).get_or_init(|| Arc::new(Column::new(self.body, |p, j| self.place(p, j))))
    }

    fn bind_rows(&self, part: &Element, mesh: &Mesh) -> Vec<Binding> {
        if part.layer == "bone" && part.span.is_none() && Arms::hold(part.main_joint) {
            let j = part.main_joint;
            let arms = (self.arms).get_or_init(|| Arms::new(self.body, self.female));
            let carrier = if part.id.starts_with("CLAVICLE_") {
                let j = usize::from(j);
                let ends = [j, j + 1].map(|j| self.body.joints[j].head_m);
                let column = self.column().clone();
                Some(Arc::new(Collar {
                    column,
                    joint: j,
                    ends,
                }) as Arc<dyn Carrier>)
            } else {
                arms.forearm(j).map(|bone| bone as Arc<dyn Carrier>)
            };
            return (mesh.vertices.iter())
                .map(|&p| Binding {
                    carrier: carrier.clone(),
                    ..Binding::rigid(arms.place(p, j), usize::from(j))
                })
                .collect();
        }
        if let Some(site) = site(part) {
            let j = part.main_joint;
            let level = Level::new(self.column(), site, |p| self.place(p, j));
            let above = level.above().map(|bone| Arc::new(bone) as Arc<dyn Carrier>);
            let shares = above.as_ref().map(|_| upward(site, mesh));
            let carrier: Arc<dyn Carrier> = Arc::new(level);
            return (mesh.vertices.iter().enumerate())
                .map(|(i, &p)| Binding {
                    carrier: Some(carrier.clone()),
                    upper: above.clone().zip(shares.as_ref().map(|s| s[i])),
                    ..Binding::rigid(self.place(p, j), usize::from(j))
                })
                .collect();
        }
        let at = |p, j: u8| Binding::rigid(self.place(p, j), usize::from(j));
        let Some((last, [a, b])) = part.span else {
            let map = match part.layer.as_str() {
                // The diaphragm spans the inside of the ribs, so it fits with them and the lungs,
                // not with the flesh outside them.
                "muscle" if part.concept != "DIAPHRAGM" => Self::flesh,
                _ => Self::place,
            };
            let j = part.main_joint;
            return (mesh.vertices.iter())
                .map(|&p| Binding::rigid(map(self, p, j), usize::from(j)))
                .collect();
        };
        let d = sub(b, a);
        let along = |p| dot(sub(p, a), d) / dot(d, d);
        let taut: Vec<_> = mesh
            .vertices
            .iter()
            .map(|&p| {
                Binding::blend(
                    at(p, part.main_joint),
                    at(p, last),
                    smooth(along(p), 0., 1.),
                )
            })
            .collect();
        if part.layer == "ligament" {
            return taut;
        }
        let origin = part.layer != "tendon";
        let rest: Vec<_> = (taut.iter().zip(&mesh.vertices))
            .map(|(v, &p)| {
                let t = along(p).clamp(0., 1.);
                let free = mix(
                    self.flesh(p, part.main_joint),
                    self.flesh(p, last),
                    smooth(t, 0., 1.),
                );
                mix(v.rest_m, free, 4. * t * (1. - t))
            })
            .collect();
        let sleeve = Sleeve::new(self.body, part.main_joint, last, &rest);
        if sleeve.skin.is_empty() {
            return taut;
        }
        mesh.vertices
            .iter()
            .zip(rest)
            .map(|(&p, r)| sleeve.bind(r, along(p), origin))
            .collect()
    }

    pub fn pose(&self, bindings: &[Binding], f: &Frame) -> Result<Vec<Point>> {
        f.check(self.body)?;
        if bindings.iter().any(|b| {
            b.joints.iter().any(|&j| j as usize >= crate::JOINTS)
                || b.weights.iter().any(|&w| w < 0.)
                || (b.weights.iter().sum::<f64>() - 1.).abs() > 1e-8
                || b.rest_m.iter().chain(&b.weights).any(|x| !x.is_finite())
        }) {
            return Err(super::bad());
        }
        // All points of a bone share its motion, so work it out once.
        let mut last: [Option<(&Arc<dyn Carrier>, _)>; 2] = [None; 2];
        let mut carried = |k: usize, bone, p| {
            let (turn, shift) = match last[k] {
                Some((same, motion)) if Arc::ptr_eq(same, bone) => motion,
                _ => last[k].insert((bone, bone.motion(f))).1,
            };
            add(rot(turn, p), shift)
        };
        Ok((bindings.iter())
            .map(|b| {
                let Some(bone) = &b.carrier else {
                    return b.at(self.body, f);
                };
                let p = carried(0, bone, b.rest_m);
                match &b.upper {
                    Some((above, share)) => mix(p, carried(1, above, b.rest_m), *share),
                    None => p,
                }
            })
            .collect())
    }
}
