//! Bind each ten-point Sculta wet sweep to the same material on the lid
//! for every action. Work in the authored rest chart before fitting either
//! mesh. A closest point reselected during a blink can swap banks.
use super::{express::LidRoot, pack::Part};
use crate::{
    Point,
    collider::closest,
    math::{add, dist, mul},
};

pub(super) const RING: usize = 10;

/// An axial probe can go through a lid when the shelf faces up. Find the
/// closest point in three dimensions, including triangle edges and corners.
/// The rest chart and these attachment weights are shared across all fits.
pub(super) fn bind(face: &Part, sweep: &[Point]) -> Option<Vec<LidRoot>> {
    let (rings, tail) = sweep.as_chunks::<RING>();
    if !tail.is_empty() || rings.len() != 60 {
        return None;
    }
    let centres: Vec<_> = rings
        .iter()
        .map(|ring| mul(ring.iter().copied().fold([0.; 3], add), 1. / RING as f64))
        .collect();
    let mut best = [1.; 60];
    let mut roots = [None; 60];
    // A station a millimetre off the lid cannot be a valid attachment.
    // Exclude triangles outside the swept box before checking stations.
    let lo = [0, 1, 2].map(|k| centres.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min) - 1.);
    let hi = [0, 1, 2].map(|k| {
        centres
            .iter()
            .map(|p| p[k])
            .fold(f64::NEG_INFINITY, f64::max)
            + 1.
    });
    for &triangle in &face.faces {
        let points = triangle.map(|i| face.rest_mm[i as usize]);
        let [a, b, c] = points;
        let min = [0, 1, 2].map(|k| a[k].min(b[k]).min(c[k]));
        let max = [0, 1, 2].map(|k| a[k].max(b[k]).max(c[k]));
        if (0..3).any(|k| max[k] < lo[k] || min[k] > hi[k]) {
            continue;
        }
        for (i, &centre) in centres.iter().enumerate() {
            if (0..3).any(|k| centre[k] < min[k] - best[i] || centre[k] > max[k] + best[i]) {
                continue;
            }
            let (p, weights) = closest(centre, points);
            let d = dist(centre, p);
            if d < best[i] {
                best[i] = d;
                roots[i] = Some(LidRoot { triangle, weights });
            }
        }
    }
    roots.into_iter().collect()
}
