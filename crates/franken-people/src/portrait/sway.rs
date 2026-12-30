//! Damped motion for the hair that hangs free of the head.
//!
//! Loose hair hangs in chains of joints. Each link is a pendulum on the end of the link above
//! it, with a spring towards its groomed direction. On a still, upright head every link rests
//! in that direction, so the groomed shape does not change. The chains do not touch each other.
use super::hair::Shell;
use crate::{
    Body, JOINTS, Sample,
    gltf::{Buffer, orientation, y_up},
    math::{Point, Q, add, arc, compose, cross, dot, length, mix, mul, rot, sub, unit},
    rig::inverse,
};
use serde_json::{Value, json};

const GRAVITY: Point = [0., 0., -9.81];
const STEP_S: f64 = 1. / 600.;
/// Time for the hair to come to rest in the first pose before a clip starts.
const SETTLE_S: f64 = 5.;

/// A row of joints from the hinge to the tip.
pub(super) struct Chain {
    /// Groomed positions in fitted millimetres.
    pub at: Vec<Point>,
    /// Length of hair that each link carries, in fitted millimetres.
    pub step: f64,
    /// Least distance that each joint keeps from the skin, in fitted millimetres.
    pub clear: Vec<f64>,
    /// Turning rate that the hair's own stiffness adds, in radians per second.
    pub stiff: f64,
    /// Share of critical damping.
    pub damping: f64,
}

impl Chain {
    pub(super) fn links(&self) -> usize {
        self.at.len() - 1
    }
}

struct Link {
    /// Groomed direction in the frame of the head.
    rest: Point,
    len_mm: f64,
    /// Inverse length of the pendulum below this joint, per metre.
    pull: f64,
    spring: f64,
    /// Constant term that holds the groomed direction against gravity on an upright head.
    hold: Point,
    drag: f64,
    clear: f64,
}

/// What drives a chain at one instant.
#[derive(Clone, Copy)]
struct Drive {
    head: Q,
    /// Angular velocity of the head.
    spin: Point,
    /// Acceleration of the hinge.
    push: Point,
    /// From the frame of the head to those of the neck and the shoulders, in fitted
    /// millimetres.
    below: [(Q, Point); 2],
}

impl Drive {
    fn between(&self, next: &Self, t: f64) -> Self {
        let turn = |a: Q, b: Q| {
            let mut q = a;
            *q.slerp(&b, t)
        };
        Self {
            head: turn(self.head, next.head),
            spin: mix(self.spin, next.spin, t),
            push: mix(self.push, next.push, t),
            below: [0, 1].map(|i| {
                let (a, b) = (self.below[i], next.below[i]);
                (turn(a.0, b.0), mix(a.1, b.1, t))
            }),
        }
    }
}

pub(super) struct Sway {
    pub chains: Vec<Chain>,
    pub shell: Shell,
    /// Groomed heights where the head gives way to the neck and the neck to the shoulders,
    /// in fitted millimetres.
    pub levels: [f64; 2],
}

impl Sway {
    pub(super) fn joints(&self) -> usize {
        self.chains.iter().map(Chain::links).sum()
    }

    /// Rotation of every hair joint relative to its parent, for each sample.
    pub(super) fn swing(&self, body: &Body, samples: &[Sample]) -> Vec<Vec<Q>> {
        let mut out = Vec::with_capacity(self.joints());
        for chain in &self.chains {
            let frames = self.run(chain, body, samples);
            for k in 0..chain.links() {
                out.push(
                    frames
                        .iter()
                        .map(|f| match k {
                            0 => f[0],
                            _ => compose(inverse(f[k - 1]), f[k]),
                        })
                        .collect(),
                );
            }
        }
        out
    }

    /// Turn of each link from its groomed direction, in the frame of the head.
    pub(super) fn run(&self, chain: &Chain, body: &Body, samples: &[Sample]) -> Vec<Vec<Q>> {
        let links = links(chain);
        let drives = drives(chain.at[0], body, samples);
        let mut way: Vec<Point> = links.iter().map(|l| rot(drives[0].head, l.rest)).collect();
        let mut rate = vec![[0.; 3]; links.len()];
        let still = Drive {
            spin: [0.; 3],
            push: [0.; 3],
            ..drives[0]
        };
        for _ in 0..(SETTLE_S / STEP_S) as usize {
            self.step(&links, chain.at[0], &still, STEP_S, &mut way, &mut rate);
        }
        let turns = |d: &Drive, way: &[Point]| {
            let back = inverse(d.head);
            let turn = |(l, &w): (&Link, &Point)| arc(l.rest, rot(back, w));
            links.iter().zip(way).map(turn).collect::<Vec<_>>()
        };
        let mut out = vec![turns(&drives[0], &way)];
        for (pair, at) in drives.windows(2).zip(samples.windows(2)) {
            let span = at[1].time_s - at[0].time_s;
            let steps = (span / STEP_S).ceil().max(1.);
            for i in 1..=steps as usize {
                let now = pair[0].between(&pair[1], i as f64 / steps);
                self.step(&links, chain.at[0], &now, span / steps, &mut way, &mut rate);
            }
            out.push(turns(&pair[1], &way));
        }
        out
    }

    fn step(
        &self,
        links: &[Link],
        hinge: Point,
        now: &Drive,
        dt: f64,
        way: &mut [Point],
        rate: &mut [Point],
    ) {
        let mut push = now.push;
        for ((l, d), w) in links.iter().zip(way.iter_mut()).zip(rate.iter_mut()) {
            let goal = add(mul(rot(now.head, l.rest), l.spring), rot(now.head, l.hold));
            let slip = sub(*w, cross(now.spin, *d));
            let force = add(
                mul(sub(GRAVITY, push), l.pull),
                sub(goal, mul(slip, l.drag)),
            );
            let force = sub(force, mul(*d, dot(force, *d)));
            // The end of this link carries the hinge of the next.
            let gain = sub(force, mul(*d, dot(*w, *w)));
            push = add(push, mul(gain, l.len_mm * 0.001));
            *w = add(*w, mul(force, dt));
            *d = unit(add(*d, mul(*w, dt)));
            *w = sub(*w, mul(*d, dot(*w, *d)));
        }
        // Keep every joint off the skin.
        let back = inverse(now.head);
        let mut from = hinge;
        for ((l, d), w) in links.iter().zip(way.iter_mut()).zip(rate.iter_mut()) {
            let mut along = rot(back, *d);
            let to = add(from, mul(along, l.len_mm));
            let kept = self.keep(to, l.clear, &now.below);
            let moved = sub(kept, to);
            if length(moved) > 1e-9 {
                along = unit(sub(kept, from));
                *d = rot(now.head, along);
                let out = rot(now.head, unit(moved));
                *w = sub(*w, mul(out, dot(*w, out).min(0.)));
                *w = sub(*w, mul(*d, dot(*w, *d)));
            }
            from = add(from, mul(along, l.len_mm));
        }
    }

    /// Move a point out of the head, the neck and the shoulders. Each of them only blocks the
    /// heights that it fills itself.
    fn keep(&self, mut p: Point, clear: f64, below: &[(Q, Point); 2]) -> Point {
        let [jaw, collar] = self.levels;
        if p[2] > jaw {
            p = self.shell.lift(p, clear);
        }
        for (&(turn, shift), (low, high)) in below
            .iter()
            .zip([(collar, jaw), (f64::NEG_INFINITY, collar)])
        {
            let there = add(rot(turn, p), shift);
            if there[2] > low && there[2] <= high {
                p = rot(inverse(turn), sub(self.shell.lift(there, clear), shift));
            }
        }
        p
    }

    /// Add the joints as children of the head. Returns the index of the first one.
    pub(super) fn attach(&self, body: &Body, turns: &[Vec<Q>], nodes: &mut Vec<Value>) -> usize {
        let first = nodes.len();
        let head = head(body);
        let mut i = first;
        for (c, chain) in self.chains.iter().enumerate() {
            nodes[head]["children"]
                .as_array_mut()
                .expect("the head carries the eyes")
                .push(json!(i));
            let mut above = mul(body.joints[head].head_m, 1000.);
            for k in 0..chain.links() {
                let mut node = json!({"name":format!("hair{:02}.{}",c + 1,k + 1),
                    "translation":y_up(mul(sub(chain.at[k],above),0.001)),
                    "rotation":orientation(turns[i - first][0])});
                if k + 1 < chain.links() {
                    node["children"] = json!([i + 1]);
                }
                nodes.push(node);
                above = chain.at[k];
                i += 1;
            }
        }
        first
    }

    /// A skin over the fitted rig followed by the hair joints.
    pub(super) fn skin(&self, body: &Body, first: usize, data: &mut Buffer) -> Value {
        let hair = self
            .chains
            .iter()
            .flat_map(|c| c.at[..c.links()].iter().map(|&p| mul(p, 0.001)));
        let binds = body.joints.iter().map(|j| j.head_m).chain(hair).map(|p| {
            let [x, y, z] = y_up(p);
            [
                1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., -x, -y, -z, 1.,
            ]
        });
        let binds = data.floats(binds, "MAT4", false, false);
        let joints: Vec<usize> = (0..JOINTS).chain(first..first + self.joints()).collect();
        json!({"name":"Fitted rig and hair","inverseBindMatrices":binds,"skeleton":0,"joints":joints})
    }

    /// Add one rotation channel for every hair joint to a clip.
    pub(super) fn animate(
        &self,
        turns: &[Vec<Q>],
        first: usize,
        clip: &mut Value,
        data: &mut Buffer,
    ) {
        let time = clip["samplers"][0]["input"].clone();
        for (i, turn) in turns.iter().enumerate() {
            let mut last = turn[0];
            let keys = turn.iter().map(|&q| {
                let q = if last.dot(&q) < 0. {
                    Q::new(-q.x, -q.y, -q.z, -q.w)
                } else {
                    q
                };
                last = q;
                orientation(q)
            });
            let keys = data.floats(keys, "VEC4", false, false);
            let samplers = clip["samplers"]
                .as_array_mut()
                .expect("a clip has samplers");
            let sampler = samplers.len();
            samplers.push(json!({"input":time,"output":keys,"interpolation":"LINEAR"}));
            clip["channels"]
                .as_array_mut()
                .expect("a clip has channels")
                .push(json!({"sampler":sampler,"target":{"node":first + i,"path":"rotation"}}));
        }
    }
}

fn head(body: &Body) -> usize {
    body.index("head").expect("the rig has a head")
}

fn links(chain: &Chain) -> Vec<Link> {
    let run: Vec<f64> = chain
        .at
        .windows(2)
        .map(|p| length(sub(p[1], p[0])))
        .collect();
    (0..run.len())
        .map(|k| {
            let rest = unit(sub(chain.at[k + 1], chain.at[k]));
            // A uniform rod swings like a point at two thirds of its length.
            let pull = 1000. / (run[k..].iter().sum::<f64>() * 2. / 3.);
            let spring = chain.stiff * chain.stiff;
            let across = sub(GRAVITY, mul(rest, dot(GRAVITY, rest)));
            Link {
                rest,
                len_mm: run[k],
                pull,
                spring,
                hold: mul(across, -pull),
                drag: 2. * chain.damping * (spring - GRAVITY[2] * pull).sqrt(),
                clear: chain.clear[k + 1],
            }
        })
        .collect()
}

/// The motion of the head and of one hinge at each sample.
fn drives(hinge: Point, body: &Body, samples: &[Sample]) -> Vec<Drive> {
    let head = head(body);
    let below = ["neck02", "spine07"].map(|n| body.index(n).expect("the rig has a spine"));
    let at: Vec<Point> = samples
        .iter()
        .map(|s| s.frame.transform(body, head, mul(hinge, 0.001)))
        .collect();
    let n = samples.len();
    (0..n)
        .map(|i| {
            let f = &samples[i].frame;
            let (a, b) = (i.saturating_sub(1), (i + 1).min(n - 1));
            let span = samples[b].time_s - samples[a].time_s;
            let spin = if span > 0. {
                let step = compose(
                    samples[b].frame.world[head],
                    inverse(samples[a].frame.world[head]),
                );
                let side = if step.w < 0. { -2. } else { 2. };
                mul([step.x, step.y, step.z], side / span)
            } else {
                [0.; 3]
            };
            // The clip is taken to begin and end at a steady speed.
            let push = if a < i && i < b {
                let (before, after) = (
                    samples[i].time_s - samples[a].time_s,
                    samples[b].time_s - samples[i].time_s,
                );
                let change = sub(
                    mul(sub(at[b], at[i]), 1. / after),
                    mul(sub(at[i], at[a]), 1. / before),
                );
                mul(change, 2. / span)
            } else {
                [0.; 3]
            };
            // Where the origin of the head's frame lies in the frames below it.
            let origin = f.transform(body, head, [0.; 3]);
            let below = below.map(|j| {
                let back = inverse(f.world[j]);
                let shift = add(rot(back, sub(origin, f.heads[j])), body.joints[j].head_m);
                (compose(back, f.world[head]), mul(shift, 1000.))
            });
            Drive {
                head: f.world[head],
                spin,
                push,
                below,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Appearance, Clip, Hair, Pose, Tone, parse, portrait::hair};

    fn ponytail() -> (Body, Sway) {
        let b = Body::fit(&parse("26y woman 165cm 60kg").unwrap())
            .unwrap()
            .with_appearance(Appearance {
                hair: Hair::Ponytail,
                tone: Tone::Warm,
                ..Appearance::default()
            });
        let parts = crate::portrait::pack::parts().unwrap();
        let mut data = Buffer::default();
        let growth = hair::Growth::new(&b);
        let drawn = hair::primitive(&b, parts, &growth, None, 4, &mut data).unwrap();
        let (_, sway) = drawn.fixed.expect("ponytail");
        (b, sway)
    }

    /// Tip of the tail in the frame of the head, in fitted millimetres.
    fn tip(chain: &Chain, turns: &[Q]) -> Point {
        let mut p = chain.at[0];
        for (pair, &q) in chain.at.windows(2).zip(turns) {
            p = add(p, rot(q, sub(pair[1], pair[0])));
        }
        p
    }

    /// The head turns 60 degrees to the left in half a second, stops and waits.
    fn turn(b: &Body, fps: u32) -> Vec<Sample> {
        let key = |t: f64, gaze: f64| json!({"time_s":t,"pose":{"angles_deg":{"gaze":gaze}}});
        let keys = [key(0., 0.), key(0.2, 0.), key(0.7, 60.), key(5., 60.)];
        let clip: Clip = serde_json::from_value(json!({"keys":keys})).unwrap();
        clip.sample(b, fps).unwrap().0
    }

    #[test]
    fn loose_hair_lags_a_turn_swings_past_and_comes_to_rest() {
        let (b, sway) = ponytail();
        let chain = &sway.chains[0];
        let groomed = chain.at[chain.links()];
        let samples = turn(&b, 60);
        // The back of the head moves to the right. Left of the groomed line is behind it.
        let side: Vec<(f64, f64)> = sway
            .run(chain, &b, &samples)
            .iter()
            .zip(&samples)
            .map(|(turns, s)| (s.time_s, tip(chain, turns)[0] - groomed[0]))
            .collect();
        let within = |a: f64, b: f64| side.iter().filter(move |s| s.0 >= a && s.0 <= b);
        assert!(within(0., 0.2).all(|s| s.1.abs() < 0.1), "{side:?}");
        let behind = within(0.2, 0.7).map(|s| s.1).fold(0., f64::max);
        let past = within(0.7, 2.).map(|s| s.1).fold(0., f64::min);
        let late = within(4., 5.).map(|s| s.1.abs()).fold(0., f64::max);
        assert!(behind > 30., "lags by {behind:.1} mm");
        assert!(past < -30., "swings past by {past:.1} mm");
        assert!(late < 5., "still {late:.1} mm away after three seconds");
        // Twice the samples give the same swing.
        let fine = turn(&b, 120);
        for (turns, s) in sway.run(chain, &b, &fine).iter().zip(&fine).step_by(2) {
            let i = side.partition_point(|c| c.0 < s.time_s - 1e-6);
            let off = tip(chain, turns)[0] - groomed[0] - side[i].1;
            assert!(off.abs() < 6., "{off:.1} mm apart at {} s", s.time_s);
        }
    }

    /// Angle of the end of the tail from straight down, glued to the head and swinging.
    fn hang(b: &Body, sway: &Sway, neck: f64) -> (f64, f64) {
        let chain = &sway.chains[0];
        let mut pose = Pose::preset("stand").unwrap();
        pose.set("neck", neck).unwrap();
        let frame = b.pose(&pose).unwrap();
        let head = frame.world[head(b)];
        let turns = sway.run(chain, b, &[Sample { time_s: 0., frame }]);
        let rest = links(chain).last().unwrap().rest;
        let down = |d: Point| (-rot(head, d)[2]).clamp(-1., 1.).acos().to_degrees();
        (down(rest), down(rot(*turns[0].last().unwrap(), rest)))
    }

    #[test]
    fn loose_hair_hangs_by_its_weight() {
        let (b, mut sway) = ponytail();
        let (glued, hung) = hang(&b, &sway, 0.);
        assert!((glued - hung).abs() < 0.1, "upright: {glued} {hung}");
        let (glued, hung) = hang(&b, &sway, -30.);
        assert!(glued > 25. && hung < 6., "tipped back: {glued} {hung}");
        // On a bowed head the tail lies along the neck. Without the neck it hangs straight.
        let (glued, resting) = hang(&b, &sway, 40.);
        sway.chains[0].clear.fill(f64::NEG_INFINITY);
        let (_, free) = hang(&b, &sway, 40.);
        assert!(free < 2., "bowed, without a neck: {free}");
        assert!(
            resting > free + 5. && resting < glued - 5.,
            "bowed: {glued} {resting}"
        );
    }
}
