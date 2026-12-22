//! Fair the two branch junctions where an axial ring splits into two
//! limbs. The linear stencil depends on the reference connectivity only.
//! In particular it commutes with the one-dimensional volume solve.
use crate::{
    Point, Result,
    basis::{Influence, Region},
    math::{add, mix, mul},
    shape::smooth,
};

struct Node {
    index: usize,
    neighbours: Vec<usize>,
    blend: f64,
    attachment: f64,
    shoulder: bool,
}

impl Node {
    /// The arm and ribs share a seam at every age. Only the saddle
    /// treatment belongs to the transition into the adult hip sections.
    fn amount(&self, adult: f64) -> f64 {
        if self.shoulder { 1. } else { adult }
    }
}

pub(crate) struct Junctions(Vec<Node>);

impl Junctions {
    pub(crate) fn new(points: &[Point], regions: &[Region], faces: &[[u32; 3]]) -> Self {
        let mut links = vec![Vec::new(); points.len()];
        // On a closed oriented manifold each incident edge occurs once
        // in each direction. Keep the original face order.
        for tri in faces {
            for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                links[tri[i] as usize].push(tri[j] as usize);
            }
        }
        let mut nodes = Vec::new();
        for (index, neighbours) in links.into_iter().enumerate() {
            let [x, y, z] = points[index].map(|d| d * 1000.);
            let blend = match regions[index] {
                Region::Leg | Region::Body if z < 1000. => {
                    0.58 * smooth(z, 725., 835.) * smooth(z, 969., 884.)
                }
                Region::Arm | Region::Body if z > 1240. => {
                    0.56 * smooth(z, 1240., 1356.)
                        * smooth(z, 1542., 1488.)
                        * smooth(x.abs(), 83., 178.)
                }
                _ => 0.,
            };
            if blend > 0. {
                let shoulder = z > 1240.;
                nodes.push(Node {
                    index,
                    neighbours,
                    blend,
                    shoulder,
                    attachment: if shoulder {
                        blend
                    } else {
                        blend * smooth(y, 12., 60.)
                    },
                });
            }
        }
        Self(nodes)
    }

    /// The underarm stencil is shared by all fits. Apply it to the
    /// common skin exactly once, before any adult-specific treatment.
    pub(crate) fn shoulders(&self, skin: &mut [Influence]) -> Result<()> {
        self.round(skin, |n| n.shoulder.then_some(n.attachment))
    }

    /// Round the posterior saddle. Keep the anterior hip free for flexion.
    pub(crate) fn attachments(&self, skin: &mut [Influence], adult: f64) -> Result<()> {
        self.round(skin, |n| {
            (!n.shoulder && n.attachment > 0.).then_some(adult * n.attachment)
        })
    }

    fn round(&self, skin: &mut [Influence], strength: impl Fn(&Node) -> Option<f64>) -> Result<()> {
        let mut next = Vec::new();
        let mut row = Vec::with_capacity(9);
        for _ in 0..2 {
            for n in &self.0 {
                let Some(t) = strength(n) else { continue };
                row.clear();
                let mut add = |i: usize, fraction: f64| {
                    let src = &skin[i];
                    for (j, w) in src.joints.into_iter().zip(src.weights) {
                        if w <= 0. {
                            break;
                        }
                        if let Some((_, amount)) = row.iter_mut().find(|(k, _)| *k == j) {
                            *amount += fraction * w;
                        } else {
                            row.push((j, fraction * w));
                        }
                    }
                };
                add(n.index, 1. - t);
                for &i in &n.neighbours {
                    add(i, t / n.neighbours.len() as f64);
                }
                next.push((n.index, Influence::from_row(&mut row)?));
            }
            for (index, weights) in next.drain(..) {
                skin[index] = weights;
            }
        }
        Ok(())
    }

    pub(crate) fn apply(&self, points: &mut [Point], adult: f64) {
        let mut next = vec![[0.; 3]; self.0.len()];
        for _ in 0..16 {
            for (node, out) in self.0.iter().zip(&mut next) {
                let sum = node
                    .neighbours
                    .iter()
                    .fold([0.; 3], |s, &i| add(s, points[i]));
                let mean = mul(sum, 1. / node.neighbours.len() as f64);
                *out = mix(points[node.index], mean, node.amount(adult) * node.blend);
            }
            for (node, &p) in self.0.iter().zip(&next) {
                points[node.index] = p;
            }
        }
    }
}
