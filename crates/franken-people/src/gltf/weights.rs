//! Four-lane skinning for the body, atlas envelope and detailed person.
//! Folding shares belongs at the file boundary. Contact sites and the full
//! export retain the original joint identities and proportions.
use crate::{Influence, rig::FOOT_STATIONS};

/// These links have identity local rotation for every pose in this rig.
/// A fixed child has the same world times inverse-bind matrix as its parent.
/// Only combine links on a single rigid span. Adjacent toes rotate through
/// the same angle about *different* pivots.
fn span(joint: u8) -> u8 {
    match joint {
        3 | 5 | 23 | 25 => joint - 1, // distal halves of thigh and shank
        7..=20 | 27..=40 => {
            let bases = FOOT_STATIONS[usize::from(joint > 20)];
            let end = bases.partition_point(|&i| i <= usize::from(joint));
            bases[end - 1] as u8
        }
        45 | 46 => 44, // the next independently driven spine link is 47
        _ => joint,
    }
}

impl Influence {
    pub(crate) fn compact(&self) -> ([u8; 4], [f64; 4]) {
        // Leave already portable bindings alone, including their joint names.
        if self.weights[4] == 0. {
            return self.full_group(0);
        }
        let mut grouped = [(0, 0.); 9];
        let mut n = 0;
        for (joint, weight) in self.joints.into_iter().zip(self.weights) {
            if weight == 0. {
                break;
            }
            let id = span(joint);
            if let Some((_, w)) = grouped[..n].iter_mut().find(|(j, _)| *j == id) {
                *w += weight;
            } else {
                grouped[n] = (id, weight);
                n += 1;
            }
        }
        grouped[..n].sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let sum = grouped[..4].iter().map(|e| e.1).sum::<f64>();
        let joints = std::array::from_fn(|i| grouped[i].0);
        let weights = std::array::from_fn(|i| grouped[i].1 / sum);
        (joints, weights)
    }

    pub(super) fn full_group(&self, group: usize) -> ([u8; 4], [f64; 4]) {
        let sum = self.weights.iter().sum::<f64>();
        let mut joints = [0; 4];
        let mut weights = [0.; 4];
        for lane in 0..4 {
            let i = 4 * group + lane;
            if i < self.weights.len() && self.weights[i] > 0. {
                joints[lane] = self.joints[i];
                weights[lane] = self.weights[i] / sum;
            }
        }
        (joints, weights)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Body, EXAMPLE_ADULT, JOINTS, Pose, controls, math::dist, parse};

    #[test]
    fn folded_links_share_a_skinning_transform_at_every_control_limit() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        for control in controls() {
            for angle in [control.min_deg, control.max_deg] {
                let mut pose = Pose::default();
                pose.set(&control.name, angle).unwrap();
                // Visit the full control lattice, including the last elbow
                // correction even when this fit reaches contact earlier.
                let frame = body.probe_bend(&pose).unwrap();
                for joint in 0..JOINTS {
                    let base = usize::from(span(joint as u8));
                    if base != joint {
                        assert_eq!(frame.local_orientation(joint), Some([0., 0., 0., 1.]));
                        for point in [[0.; 3], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]] {
                            assert!(
                                dist(
                                    frame.transform(&body, base, point),
                                    frame.transform(&body, joint, point)
                                ) < 1e-12,
                                "{} at {angle} separated {base} and {joint}",
                                control.name
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn overflow_keeps_the_upper_arm_and_distinct_toe_pivots() {
        let shoulder = Influence {
            joints: [48, 45, 44, 46, 51, 47, 0, 0, 0],
            weights: [0.64, 0.28, 0.03, 0.025, 0.02, 0.005, 0., 0., 0.],
        };
        let (j, w) = shoulder.compact();
        assert_eq!(j, [48, 44, 51, 47]);
        assert!((w[1] - 0.335).abs() < 1e-15);
        for offset in [0, 20] {
            let foot = Influence {
                joints: [6, 7, 9, 8, 10, 11, 0, 0, 0].map(|i| i + offset),
                weights: [0.375, 0.25, 0.125, 0.125, 0.0625, 0.0625, 0., 0., 0.],
            };
            let (j, w) = foot.compact();
            assert_eq!(j, [6 + offset, 7 + offset, 9 + offset, 0]);
            assert_eq!(w, [0.375, 0.375, 0.25, 0.]);
        }
    }
}
