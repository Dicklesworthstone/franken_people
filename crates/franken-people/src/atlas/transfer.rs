//! Fit internal solids in the same coordinate system as the skin. The motion
//! of a rigid component comes from one joint. A flexible span interpolates
//! transforms between the two explicitly authored attachments.
use super::{Element, Mesh};
use crate::{Body, Frame, Point, Result, basis::Region, math::*};
use serde::Serialize;

pub const METHOD: &str = "frankenpeople.atlas.sculta/2";

#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Binding {
    pub rest_m: Point,
    pub joints: [u8; 4],
    pub weights: [f64; 4],
}
impl Binding {
    fn rigid(rest_m: Point, j: usize) -> Self {
        Self {
            rest_m,
            joints: [j as u8, 0, 0, 0],
            weights: [1., 0., 0., 0.],
        }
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
    pub(crate) fn at(&self, b: &Body, f: &Frame) -> Point {
        let mut p = [0.; 3];
        for (&j, &w) in self.joints.iter().zip(&self.weights) {
            if w > 0. {
                p = add(p, mul(f.transform(b, j as usize, self.rest_m), w));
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

pub struct Registration<'b> {
    body: &'b Body,
}

impl<'b> Registration<'b> {
    pub fn new(body: &'b Body) -> Self {
        Self { body }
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
        let at = |p, j: u8| {
            Binding::rigid(
                self.body.shape.map(Region::joint(usize::from(j)), p),
                usize::from(j),
            )
        };
        mesh.vertices
            .iter()
            .map(|&p| {
                let start = at(p, part.main_joint);
                if let Some((last, [a, b])) = part.span {
                    let d = sub(b, a);
                    let fraction = dot(sub(p, a), d) / dot(d, d);
                    Binding::blend(start, at(p, last), crate::shape::smooth(fraction, 0., 1.))
                } else {
                    start
                }
            })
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
        Ok(bindings.iter().map(|b| b.at(self.body, f)).collect())
    }
}
