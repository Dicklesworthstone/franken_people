//! A key interval on the serialized clock. Follow the numerical player in
//! scripts/check_motion_surface.py, including the near-coincident branch.
use super::Rig;
use crate::{
    Point,
    math::{Q, add, compose, length, mix, mul, rot, sub, turn},
};

pub(super) struct Blend {
    a: [f64; 4],
    b: [f64; 4],
    angle: Option<f64>,
    speed: f64,
}

fn norm(q: [f64; 4]) -> f64 {
    q.iter().map(|v| v * v).sum::<f64>().sqrt()
}

impl Blend {
    pub(super) fn new(a: [f64; 4], mut b: [f64; 4]) -> Self {
        let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
        if dot < 0. {
            b = b.map(|v| -v);
        }
        let cosine = dot.abs();
        let angle = (cosine <= 0.9995).then(|| cosine.acos());

        // Both curves are positive combinations of the endpoints, with
        // coefficients summing to at least one. Their norm is bounded below
        // by the chord's distance from zero. Bound the derivative of the
        // sine blend using cos(t*angle) in [cosine,1]. Normalization divides
        // speed by at most this minimum radius. Physical angles are doubled.
        let chord = norm(std::array::from_fn(|i| b[i] - a[i]));
        let radius = (norm(a).min(norm(b)).powi(2) - chord * chord / 4.).sqrt();
        let derivative = angle.map_or(chord, |theta| {
            (theta / theta.sin()) * (chord + (1. - cosine) * norm(a))
        });
        Self {
            a,
            b,
            angle,
            speed: 2. * derivative / radius,
        }
    }

    pub(super) fn at(&self, f: f64) -> Q {
        let (u, v) = match self.angle {
            None => (1. - f, f),
            Some(t) => (((1. - f) * t).sin() / t.sin(), (f * t).sin() / t.sin()),
        };
        turn(std::array::from_fn(|i| self.a[i] * u + self.b[i] * v))
    }
}

#[derive(Clone, Copy, Default)]
struct Rates {
    omega: f64,
    alpha: f64,
    speed: f64,
    acceleration: f64,
}

impl Rates {
    fn at(self, arm: f64) -> (f64, f64) {
        (
            self.speed + self.omega * arm,
            self.acceleration + (self.omega * self.omega + self.alpha) * arm,
        )
    }
}

pub(super) struct Interval<'a> {
    rig: &'a Rig,
    turns: Vec<Blend>,
    pub(super) key: usize,
    pub(super) start: f64,
    pub(super) seconds: f64,
    pub(super) speed: f64,
    pub(super) acceleration: f64,
}

pub(super) type Points = [Vec<Point>; 2];

impl<'a> Interval<'a> {
    pub(super) fn new(rig: &'a Rig, key: usize) -> Self {
        let start = rig.times[key];
        let seconds = rig.times[key + 1] - start;
        let mut turns = Vec::with_capacity(rig.joints.len());
        let mut rates: Vec<Rates> = Vec::with_capacity(rig.joints.len());
        let (mut speed, mut acceleration) = (0_f64, 0_f64);
        for j in &rig.joints {
            let blend = match &j.keys {
                Some(keys) => Blend::new(keys[key], keys[key + 1]),
                None => Blend::new(j.rest, j.rest),
            };
            let mut r = if let Some(parent) = j.parent {
                let p = rates[parent];
                let (speed, acceleration) = p.at(length(j.offset));
                Rates {
                    speed,
                    acceleration,
                    ..p
                }
            } else {
                Rates {
                    speed: length(sub(rig.root[key + 1], rig.root[key])) / seconds,
                    ..Rates::default()
                }
            };
            // Before normalization q'' is parallel to q in either blend.
            // Thus q wedge q' is constant and the derivative of the physical
            // angular velocity is at most the squared local speed bound.
            // In a product of rotations, the mixed derivatives are covered
            // by squaring the sum of the local speeds.
            let omega = blend.speed / seconds;
            r.omega += omega;
            r.alpha += omega * omega;
            if j.radius >= 0. {
                let (v, a) = r.at(j.radius);
                speed = speed.max(v);
                acceleration = acceleration.max(a);
            }
            rates.push(r);
            turns.push(blend);
        }
        Self {
            rig,
            turns,
            key,
            start,
            seconds,
            speed: speed * rig.weight_sum,
            acceleration: acceleration * rig.weight_sum,
        }
    }

    pub(super) fn points(&self, f: f64) -> Points {
        let rig = self.rig;
        let mut world: Vec<(Point, Q)> = Vec::with_capacity(self.turns.len());
        for (joint, blend) in rig.joints.iter().zip(&self.turns) {
            let q = blend.at(f);
            let transform = match joint.parent {
                Some(parent) => {
                    let (head, orientation) = world[parent];
                    (
                        add(head, rot(orientation, joint.offset)),
                        compose(orientation, q),
                    )
                }
                None => (mix(rig.root[self.key], rig.root[self.key + 1], f), q),
            };
            world.push(transform);
        }
        rig.soles.each_ref().map(|sites| {
            sites
                .iter()
                .map(|site| {
                    let mut point = [0.; 3];
                    for term in &site.terms {
                        let (head, orientation) = world[term.joint];
                        let p = add(head, rot(orientation, term.arm));
                        point = add(point, mul(p, term.weight));
                    }
                    point
                })
                .collect()
        })
    }
}
