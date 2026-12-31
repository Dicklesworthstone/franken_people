//! Contact of the two sides of a fitted elbow. Use the arm's own anterior
//! contours in the plane of the hinge. The inside of the crease folds much
//! earlier. These are limits of the pose correction, not ranges of motion
//! measured in people.
use super::{DOWN, LENGTH};
use crate::{
    Body, Error, Joint, Point, Pose, Result, Side,
    basis::{Basis, Region},
    math::{arc, dist, dot, mix, rot, sub, unit},
};
use serde::Serialize;

/// Sides of the fold where the section correction still has full support
/// and where the contact correction starts tapering, respectively.
pub(super) const FULL_SECTION: f64 = 0.145;
pub(super) const FULL_CONTACT: f64 = 0.155;
pub(crate) const CEILING_DEG: f64 = 145.;

/// A front section of the upper arm and forearm on one circle centred
/// at the hinge. The two angles measure the tissue in front of each shaft.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct ElbowSection {
    pub radius_m: f64,
    pub upper_deg: f64,
    pub forearm_deg: f64,
    pub contact_deg: f64,
}

/// Midline approximation in a straight arm at neutral palm rotation.
/// The bend can press the two banks together until the required overlap
/// reaches the end of the full-strength contact field. No load is inferred.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct ElbowLimit {
    pub side: Side,
    pub uncompressed: ElbowSection,
    pub compression_end: ElbowSection,
    pub max_deg: f64,
}

impl Body {
    /// Maximum supported flexion of this fitted elbow, in degrees.
    pub fn elbow_limit(&self, side: Side) -> &ElbowLimit {
        &self.report().elbow_limits[usize::from(side == Side::Right)]
    }

    pub(crate) fn check_elbows(&self, pose: &Pose) -> Result<()> {
        for (key, limit) in ["left.elbow", "right.elbow"]
            .into_iter()
            .zip(&self.report().elbow_limits)
        {
            let angle = pose.angle(key);
            if angle > limit.max_deg + 1e-9 {
                return Err(Error::new(
                    "joint_limit",
                    format!(
                        "{key}={angle} exceeds the fitted forearm to upper arm contact limit of {} degrees",
                        limit.max_deg
                    ),
                    format!(
                        "Set {key} to at most {}. See fit.elbow_limits in people inspect --json.",
                        limit.max_deg
                    ),
                ));
            }
        }
        Ok(())
    }
}

/// The circle cuts the midline once on the front of each shaft. Retain
/// the first angle to touch if a fold gives more than one candidate.
/// All coordinates are in the straight hinge frame with X along the pin.
fn intersect([p, q]: [Point; 2], radius: f64, angles: &mut [Option<f64>; 2]) {
    let d = sub(q, p);
    let a = dot(d, d);
    let b = dot(p, d);
    let c = dot(p, p) - radius * radius;
    let disc = b * b - a * c;
    if a == 0. || disc < 0. {
        return;
    }
    let root = disc.sqrt();
    for t in [(-b - root) / a, (-b + root) / a] {
        if !(0. ..=1.).contains(&t) {
            continue;
        }
        let [_, y, z] = mix(p, q, t);
        if y >= 0. || z == 0. {
            continue;
        }
        let angle = (-y).atan2(z.abs());
        let out = &mut angles[usize::from(z < 0.)];
        *out = Some(out.map_or(angle, |prior| prior.max(angle)));
    }
}

pub(crate) fn measure(
    basis: &Basis,
    points: &[Point],
    joints: &[Joint],
    side: Side,
) -> Result<ElbowLimit> {
    let j = side.arm();
    let [shoulder, elbow, wrist] = [j, j + 2, j + 4].map(|k| joints[k].head_m);
    let scale = dist(shoulder, elbow) / LENGTH;
    let radii = [FULL_SECTION * scale, FULL_CONTACT * scale];
    let mut angles = [[None; 2]; 2];
    let upper = arc(unit(sub(elbow, shoulder)), DOWN);
    let lower = arc(rot(upper, unit(sub(wrist, elbow))), DOWN);
    for &face in &basis.faces {
        let ids = face.map(|i| i as usize);
        if !ids
            .iter()
            .all(|&i| basis.regions[i] == Region::Arm && basis.points[i][0] * side.sign() > 0.)
        {
            continue;
        }
        let mut p = ids.map(|i| rot(upper, sub(points[i], elbow)));
        // Straighten only the distal shaft, as in the unbent rig.
        if p.iter().all(|v| v[2] < 0.) {
            p = p.map(|v| rot(lower, v));
        } else if p.iter().any(|v| v[2] < 0.) {
            continue;
        }
        let mut ends = [[0.; 3]; 2];
        let mut n = 0;
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let (x, y) = (p[a][0], p[b][0]);
            if (x > 0.) != (y > 0.) {
                ends[n] = mix(p[a], p[b], x / (x - y));
                n += 1;
            }
        }
        if n == 2 {
            for (r, at) in radii.into_iter().zip(&mut angles) {
                intersect(ends, r, at);
            }
        }
    }
    let read = |i: usize| -> Result<ElbowSection> {
        let [Some(a), Some(b)] = angles[i] else {
            return Err(Error::new(
                "elbow_section",
                format!("Missing anterior contour on the {} elbow", side.name()),
                "Check the arm surface and hinge axes.",
            ));
        };
        Ok(ElbowSection {
            radius_m: radii[i],
            upper_deg: a.to_degrees(),
            forearm_deg: b.to_degrees(),
            contact_deg: (std::f64::consts::PI - a - b).to_degrees(),
        })
    };
    let uncompressed = read(0)?;
    let compression_end = read(1)?;
    // A reproducible setting that still lies within the measured sector.
    let max_deg = (compression_end.contact_deg * 10.)
        .floor()
        .min(10. * CEILING_DEG)
        / 10.;
    Ok(ElbowLimit {
        side,
        uncompressed,
        compression_end,
        max_deg,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Clip, Goal, Key, Site, parse};

    #[test]
    fn a_segment_can_leave_and_reenter_the_same_radius() {
        let mut out = [None; 2];
        intersect([[0., -0.03, 0.09], [0., -0.03, -0.09]], 0.06, &mut out);
        for angle in out {
            assert!((angle.unwrap().to_degrees() - 30.).abs() < 1e-10);
        }
        let mut behind = [None; 2];
        intersect([[0., 0.03, -0.09], [0., 0.03, 0.09]], 0.06, &mut behind);
        assert_eq!(behind, [None; 2]);
    }

    #[test]
    fn elbow_contact_uses_each_fitted_arm_in_pose_clip_and_reach() {
        let mut prev = [181.; 2];
        for kg in [78, 100, 118, 130] {
            let body = Body::fit(&parse(&format!("28y man 178cm {kg}kg")).unwrap()).unwrap();
            for (last, side) in prev.iter_mut().zip([Side::Left, Side::Right]) {
                let limit = body.elbow_limit(side);
                assert_eq!(limit.side, side);
                let m = limit.max_deg;
                assert!(
                    m > limit.uncompressed.contact_deg && m <= limit.compression_end.contact_deg
                );
                assert!(m < *last, "{kg} {limit:?}");
                *last = m;
                assert!(m + 1. <= CEILING_DEG);
                let key = format!("{}.elbow", side.name());
                let mut p = Pose::preset("stand").unwrap();
                p.set(&key, m).unwrap();
                let f = body.pose(&p).unwrap();
                let mut goal = Goal::new(side, f.heads()[side.arm()]);
                goal.site = Site::Wrist;
                let (target, report) = body.reach(&p, std::slice::from_ref(&goal), false).unwrap();
                assert!(target.angle(&key) <= m + 1e-9);
                assert!(
                    report
                        .active_limits
                        .contains(&format!("{}.forearm_contact", side.name()))
                );
                assert!(!report.reached);
                let mut clip = Clip {
                    keys: vec![
                        Key {
                            time_s: 0.,
                            pose: Pose::preset("stand").unwrap(),
                        },
                        Key {
                            time_s: 1.,
                            pose: p.clone(),
                        },
                    ],
                    ..Clip::default()
                };
                assert_eq!(clip.pose_at(&body, 1.).unwrap().angle(&key), m);
                p.set(&key, m + 1.).unwrap();
                let err = body.pose(&p).unwrap_err();
                assert_eq!(err.code, "joint_limit");
                assert!(err.message.contains(&key) && err.message.contains("contact"));
                clip.keys[1].pose = p.clone();
                assert!(clip.pose_at(&body, 0.).is_ok());
                assert_eq!(clip.pose_at(&body, 1.).unwrap_err().code, "joint_limit");
                assert_eq!(clip.sample(&body, 8).unwrap_err().code, "joint_limit");
                assert_eq!(
                    body.reach(&p, &[goal], false).unwrap_err().code,
                    "joint_limit"
                );
            }
        }
        let small = Body::fit(&parse("28y woman 175cm 50kg").unwrap()).unwrap();
        assert_eq!(small.elbow_limit(Side::Left).max_deg, CEILING_DEG);
    }
}
