//! Widen the bending band on the compressive side of a thick joint.
//! Evaluate once in the bind frame. Native and glTF skinning then use the
//! same ordinary, nonnegative linear blend, independent of the chosen pose.
use crate::{
    Point,
    basis::{Basis, Influence, Region},
    shape::{Shape, smooth},
};
use std::sync::Arc;

/// Move part of a group's influence to adjacent joints. Retain the existing
/// proportions within the donating group, including at stitched crossings.
fn transfer(row: &mut Vec<(u8, f64)>, from: impl Fn(u8) -> bool, amount: f64, to: &[(u8, f64)]) {
    let total: f64 = row.iter().filter(|&&(j, _)| from(j)).map(|&(_, w)| w).sum();
    let moved = total.min(amount);
    if moved <= 0. {
        return;
    }
    for (j, w) in row.iter_mut() {
        if from(*j) {
            *w *= 1. - moved / total;
        }
    }
    for &(id, part) in to {
        if part <= 0. {
            continue;
        }
        if let Some((_, w)) = row.iter_mut().find(|(j, _)| *j == id) {
            *w += part * moved;
        } else {
            row.push((id, part * moved));
        }
    }
}

impl Influence {
    pub(crate) fn from_row(row: &mut [(u8, f64)]) -> crate::Result<Self> {
        let mut out = Self {
            joints: [0; 9],
            weights: [0.; 9],
        };
        let sum = row.iter().map(|e| e.1).sum::<f64>();
        if row.is_empty()
            || row.len() > out.weights.len()
            || !sum.is_finite()
            || (sum - 1.).abs() > 1e-10
            || row.iter().any(|e| e.1 <= 0.)
        {
            return Err(crate::basis::asset_error());
        }
        row.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        for (slot, &(j, w)) in row.iter().enumerate() {
            out.joints[slot] = j;
            out.weights[slot] = w / sum;
        }
        Ok(out)
    }
}

impl Shape {
    /// A broader shoulder carries part of the back of the arm. On a
    /// slender limb, taper the clavicle's influence before the elbow.
    /// Otherwise bending the arm can pull its inner surface inside out.
    /// Preserve the sum and leave the forearm weights alone.
    fn shoulder_attachment(&self, [x, y, z]: Point, binding: &mut Influence) -> crate::Result<()> {
        let amount = 0.24
            * self.developed
            * smooth(y, 2., 42.)
            * smooth(z, 1190., 1290.)
            * smooth(x.abs(), 193., 221.)
            * smooth(x.abs(), 324., 286.);
        let taper = 0.32 * self.slender * smooth(z, 1300., 1200.);
        if amount == 0. && taper == 0. {
            return Ok(());
        }
        let collar = if x > 0. { 48 } else { 74 };
        let locate = |id| binding.joints.iter().position(|&j| j == id);
        let (Some(a), Some(b)) = (locate(collar), locate(collar + 3)) else {
            return Ok(());
        };
        let total = binding.weights[a] + binding.weights[b];
        let h = z - 0.60 * (x.abs() - 187.);
        let broadened = amount * (total * smooth(h, 990., 1660.) - binding.weights[a]);
        let moved = broadened - taper * (binding.weights[a] + broadened);
        binding.weights[a] += moved;
        binding.weights[b] -= moved;
        let mut row = std::array::from_fn::<_, 9, _>(|k| (binding.joints[k], binding.weights[k]));
        let n = row.partition_point(|&(_, w)| w > 0.);
        *binding = Influence::from_row(&mut row[..n])?;
        Ok(())
    }

    pub(crate) fn fold_weights(&self, basis: &Basis) -> crate::Result<Option<Arc<[Influence]>>> {
        // The knee and hip compress on opposite sides. Spread a fraction
        // of their additional transverse span over the original fold.
        let extra = 0.65 * 224. * (self.transverse - 1.).max(0.) * self.adult;
        if self.adult == 0. {
            return Ok(None);
        }
        let mut skin = basis.influences.clone();
        basis.junctions.attachments(&mut skin, self.adult)?;
        let mut row = Vec::with_capacity(9);
        for (i, binding) in skin.iter_mut().enumerate() {
            let [x, y, z] = basis.points[i].map(|v| v * 1000.);
            let region = basis.regions[i];
            if region == Region::Arm && (self.developed > 0. || self.slender > 0.) {
                self.shoulder_attachment([x, y, z], binding)?;
                continue;
            }
            if !matches!(region, Region::Leg | Region::Body) || !(214.0..1250.).contains(&z) {
                continue;
            }
            let posterior = smooth(y, -29., 36.);
            let k = 61. + 164. * posterior;
            let l = k + extra * posterior;
            let knee = smooth(z, 501. - l, 501. + l) - smooth(z, 501. - k, 501. + k);
            let anterior = smooth(y, 30., -89.);
            let a = 82. + 142. * anterior;
            // The larger quadriceps and the deeper lower abdomen of the
            // developed form meet here even at unit transverse scale.
            let b = a + (extra + 32. * self.developed) * anterior;
            let support =
                1. - smooth(x.abs(), 124., 4.) * smooth(y, -50., 94.) * smooth(z, 745., 891.);
            let hip = (smooth(z, 940. + b, 940. - b) - smooth(z, 940. + a, 940. - a)) * support;
            // Transfer part of the posterior saddle to the root. Otherwise
            // turning out the thighs reverses the order of adjacent rings.
            let seat = 0.32
                * self.adult
                * smooth(y, 16., 85.)
                * smooth(z, 710., 858.)
                * smooth(z, 1010., 945.);
            if knee == 0. && hip == 0. && seat == 0. {
                continue;
            }
            row.clear();
            row.extend(
                binding
                    .joints
                    .into_iter()
                    .zip(binding.weights)
                    .filter(|&(_, w)| w > 0.),
            );
            let side = if x > 0. { 0 } else { 20 };
            if knee > 0. {
                transfer(&mut row, |j| j == side + 4, knee, &[(side + 3, 1.)]);
            } else if knee < 0. {
                transfer(
                    &mut row,
                    |j| j == side + 3 || j == side + 2,
                    -knee,
                    &[(side + 4, 1.)],
                );
            }
            if hip > 0. {
                let left = smooth(x, -132., 132.);
                transfer(
                    &mut row,
                    |j| j == 0 || (41..=44).contains(&j),
                    hip,
                    &[(2, left), (22, 1. - left)],
                );
            } else if hip < 0. {
                transfer(&mut row, |j| matches!(j, 2 | 3 | 22 | 23), -hip, &[(0, 1.)]);
            }
            if seat > 0. {
                let leg = |j| matches!(j, 2 | 22);
                let amount = row
                    .iter()
                    .filter(|(j, _)| leg(*j))
                    .map(|(_, w)| w)
                    .sum::<f64>()
                    * seat;
                transfer(&mut row, leg, amount, &[(0, 1.)]);
            }
            row.retain(|&(_, w)| w > 0.);
            *binding = Influence::from_row(&mut row)?;
        }
        Ok(Some(skin.into()))
    }
}
