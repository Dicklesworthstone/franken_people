//! Measure what a glTF player does between keys. Re-solving a pose at the
//! midpoint would reapply the foot constraint and hide interpolation errors.
//! The values are estimates before f32 rounding, not continuous bounds.
use super::Weights;
use crate::{
    Body, Frame, Influence, Point, Sample, Support,
    math::{add, mix, mul, sub},
};
use serde::Serialize;
use serde_json::{Value, json};

pub(super) const BAND_M: f64 = 0.004;

struct Site {
    rest: Point,
    binding: Influence,
    start: Point,
}

impl Site {
    // The sole is outside every corrective morph. Keep the very same material
    // sites and influence count from the first frame through the last.
    fn at(&self, body: &Body, frame: &Frame) -> Point {
        let mut point = [0.; 3];
        for (&joint, &weight) in self.binding.joints.iter().zip(&self.binding.weights) {
            if weight == 0. {
                break;
            }
            let p = frame.transform(body, usize::from(joint), self.rest);
            point = add(point, mul(p, weight));
        }
        point
    }
}

#[derive(Default, Serialize)]
struct Phase {
    samples: usize,
    min_floor_m: f64,
    max_floor_m: f64,
    peak_displacement_m: f64,
    peak_horizontal_m: f64,
    peak_vertical_m: f64,
}

impl Phase {
    fn observe(&mut self, body: &Body, frame: &Frame, sites: &[Site]) {
        let mut floor = f64::INFINITY;
        let mut horizontal = 0_f64;
        let mut total = 0_f64;
        for site in sites {
            let p = site.at(body, frame);
            floor = floor.min(p[2]);
            let [x, y, z] = sub(p, site.start);
            let xy = x * x + y * y;
            total = total.max(xy + z * z);
            horizontal = horizontal.max(xy);
            self.peak_vertical_m = self.peak_vertical_m.max(z.abs());
        }
        if self.samples == 0 {
            self.min_floor_m = floor;
            self.max_floor_m = floor;
        }
        self.samples += 1;
        self.min_floor_m = self.min_floor_m.min(floor);
        self.max_floor_m = self.max_floor_m.max(floor);
        self.peak_displacement_m = self.peak_displacement_m.max(total.sqrt());
        self.peak_horizontal_m = self.peak_horizontal_m.max(horizontal.sqrt());
    }
}

#[derive(Default)]
struct Sole {
    sites: Vec<Site>,
    keys: Phase,
    midpoints: Phase,
}

impl Sole {
    fn report(&self) -> Value {
        if self.sites.is_empty() {
            return Value::Null;
        }
        json!({"vertices":self.sites.len(), "keys":self.keys, "midpoints":self.midpoints})
    }
}

fn midpoint(body: &Body, a: &Frame, b: &Frame) -> Frame {
    let local = a
        .local
        .iter()
        .copied()
        .zip(&b.local)
        .map(|(mut q, next)| *q.slerp(next, 0.5))
        .collect();
    body.forward(local, Support::Free, mix(a.shift_m(), b.shift_m(), 0.5))
}

pub(super) fn measure(body: &Body, samples: &[Sample], weights: Weights) -> Value {
    let mut soles = [Sole::default(), Sole::default()];
    for (&rest, &row) in body.vertices().iter().zip(body.skin()) {
        // The independent reader selects sites from the packed position.
        if f64::from(rest[2] as f32) >= BAND_M || rest[0] == 0. {
            continue;
        }
        let mut binding = row;
        if weights == Weights::Four {
            let (joints, shares) = row.compact();
            binding.joints[..4].copy_from_slice(&joints);
            binding.weights[..4].copy_from_slice(&shares);
            binding.weights[4..].fill(0.);
        } else {
            let total = row.weights.iter().sum::<f64>();
            binding.weights = row.weights.map(|w| w / total);
        }
        let mut site = Site {
            rest,
            binding,
            start: [0.; 3],
        };
        site.start = site.at(body, &samples[0].frame);
        soles[usize::from(rest[0] < 0.)].sites.push(site);
    }
    let mut previous = None;
    for sample in samples {
        let between = previous.map(|a| midpoint(body, a, &sample.frame));
        for sole in &mut soles {
            if sole.sites.is_empty() {
                continue;
            }
            sole.keys.observe(body, &sample.frame, &sole.sites);
            if let Some(frame) = &between {
                sole.midpoints.observe(body, frame, &sole.sites);
            }
        }
        previous = Some(&sample.frame);
    }
    json!({
        "kind":"kinematic_before_f32_rounding",
        "bind_band_m":BAND_M, "travel_origin":"first_key",
        "L":soles[0].report(), "R":soles[1].report()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Clip, EXAMPLE_ADULT, EXAMPLE_CHILD, Pose, parse};

    #[test]
    fn player_drift_between_planted_keys_decreases_with_sampling_interval() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let clip = Clip::preset("squat", 2.5).unwrap();
        for (fps, count) in [(8, 21), (24, 61)] {
            let (samples, _) = clip.sample(&body, fps).unwrap();
            let motion = measure(&body, &samples, Weights::Four);
            for side in ["L", "R"] {
                let keys = &motion[side]["keys"];
                let between = &motion[side]["midpoints"];
                assert_eq!(keys["samples"], count);
                assert_eq!(between["samples"], count - 1);
                assert!(keys["peak_displacement_m"].as_f64().unwrap() < 1e-6);
                let travel = between["peak_displacement_m"].as_f64().unwrap();
                let floor = between["min_floor_m"].as_f64().unwrap();
                if fps == 8 {
                    assert!(travel > 0.002 && floor < -0.0015);
                } else {
                    assert!(travel < 0.002 && floor > -0.0015);
                }
            }
        }
    }

    #[test]
    fn floor_is_absolute_and_travel_begins_at_first_key() {
        let body = Body::fit(&parse(EXAMPLE_CHILD).unwrap()).unwrap();
        let frame = |time_s, translation_m| Sample {
            time_s,
            frame: body
                .pose(&Pose {
                    translation_m,
                    support: Support::Free,
                    ..Pose::default()
                })
                .unwrap(),
        };
        let samples = [frame(0., [0., 0., 0.01]), frame(0.4, [0.03, 0., 0.05])];
        for weights in [Weights::Four, Weights::All] {
            let motion = measure(&body, &samples, weights);
            for side in ["L", "R"] {
                let keys = &motion[side]["keys"];
                let between = &motion[side]["midpoints"];
                for (row, name, want) in [
                    (keys, "min_floor_m", 0.01),
                    (keys, "max_floor_m", 0.05),
                    (keys, "peak_vertical_m", 0.04),
                    (keys, "peak_horizontal_m", 0.03),
                    (keys, "peak_displacement_m", 0.05),
                    (between, "min_floor_m", 0.03),
                    (between, "peak_displacement_m", 0.025),
                ] {
                    assert!(
                        (row[name].as_f64().unwrap() - want).abs() < 1e-6,
                        "{name} {row}"
                    );
                }
            }
        }
    }
}
