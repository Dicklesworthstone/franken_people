//! Keep the skin over the arm before fitting the atlas. Use the same
//! original bone landmarks and placements without opening a solids file.
use super::{Arms, COUNT, FIRST, SITES, mirror, thickness};
use crate::{
    Error, Joint, Person, Point, Result,
    basis::{Basis, Region},
    collider::closest,
    math::{add, cross, dot, length, mul, normals, sub, unit},
    shape::smooth,
    skeleton::Skeleton,
};

// Design allowances in metres, not measured tissue depths. Leave room
// beyond the 2.2 mm atlas cover for sampling and the final volume solve.
const COVER_M: f64 = 0.0028;
const WIDTH_M: f64 = 0.024;
// The anterior edge of the acromion. Lift the flesh here without adding
// another dent to the registered blade or changing its motion weights.
pub(super) const FRONT: (usize, Point) = (FIRST + 1, [0.1783, -0.0174, 1.5037]);

struct Lift {
    at: Point,
    normal: Point,
    lack: f64,
    amount: f64,
}

fn lift(p: Point, sites: &[Lift], width: f64) -> Point {
    let mut delta = [0.; 3];
    for site in sites {
        let v = sub(p, site.at);
        let q = dot(v, v) / width.powi(2);
        if q < 25. {
            delta = add(delta, mul(site.normal, site.amount * (-0.5 * q).exp()));
        }
    }
    delta
}

// Adjacent sites often support the same piece of skin. Fit nonnegative
// amplitudes in a fixed order, accounting for what the neighbours provide.
// A site's own coefficient in its normal direction is one.
fn solve(sites: &mut [Lift], width: f64) {
    for _ in 0..12 {
        for i in 0..sites.len() {
            let site = &sites[i];
            let gap = site.lack - dot(lift(site.at, sites, width), site.normal);
            sites[i].amount = (sites[i].amount + gap).max(0.);
        }
    }
}

// Restrict the search in the drawn body. A neighbouring limb can lie
// closer than the intended patch after the fit. Interpolate the normals
// across each face so that crossing a shared edge does not jerk the skin.
struct Skin<'a> {
    basis: &'a Basis,
    points: &'a [Point],
    normals: Vec<Point>,
    faces: Vec<[u32; 3]>,
}

impl Skin<'_> {
    fn nearest(&self, site: Point, drawn: Point) -> Result<Lift> {
        let mut best = f64::INFINITY;
        let mut found = None;
        for &triangle in &self.faces {
            let from = sub(self.basis.points[triangle[0] as usize], drawn);
            if dot(from, from) > 0.095 * 0.095 {
                continue;
            }
            let tri = triangle.map(|i| self.points[i as usize]);
            let (at, bary) = closest(site, tri);
            let v = sub(site, at);
            let d2 = dot(v, v);
            if d2 < best {
                best = d2;
                let normal = unit(triangle.into_iter().zip(bary).fold([0.; 3], |n, (i, w)| {
                    add(n, mul(self.normals[i as usize], w))
                }));
                found = Some(Lift {
                    at,
                    normal,
                    lack: dot(v, normal) + COVER_M,
                    amount: 0.,
                });
            }
        }
        found.filter(|s| length(s.normal) > 0.).ok_or_else(|| {
            Error::new(
                "arm_support",
                format!("No usable skin normal near the arm landmark at {drawn:?} m"),
                "Check the drawn arm and torso regions and their triangles.",
            )
        })
    }
}

/// Round the midshaft in the plane perpendicular to the humerus.
/// Expand the narrow axis at the expense of the deep axis. Changing
/// both about the same centre preserves section area.
fn round_arm(p: Point, elbow: Point, shoulder: Point, gain: f64) -> Point {
    let v = sub(shoulder, elbow);
    let from = sub(p, elbow);
    let t = dot(v, from) / dot(v, v);
    let w = smooth(t, 0.15, 0.44) * smooth(t, 0.87, 0.61);
    if w == 0. {
        return [0.; 3];
    }
    let u = unit(cross([0., 1., 0.], v));
    let y = unit(cross(v, u));
    let a = 1. + gain * w;
    add(
        mul(u, (a - 1.) * dot(from, u)),
        mul(y, (a.recip() - 1.) * dot(from, y)),
    )
}

pub(crate) fn support_arms(
    person: &Person,
    b: &Basis,
    joints: &[Joint],
    skeleton: &Skeleton,
    points: &[Point],
) -> Result<Vec<(usize, Point)>> {
    let age = person.request.age_years;
    let even = thickness(person);
    let width = WIDTH_M * even;
    let region = |i: usize| matches!(b.regions[i], Region::Arm | Region::Body);
    let skin = Skin {
        basis: b,
        points,
        normals: normals(points, &b.faces),
        faces: b
            .faces
            .iter()
            .copied()
            .filter(|f| {
                let k = f[0] as usize;
                region(k) && (0.85..1.61).contains(&b.points[k][2])
            })
            .collect(),
    };
    let support = |side| -> Result<Vec<Lift>> {
        let limbs = Arms::limbs(b, joints, skeleton, age, side, even);
        let mut sites = Vec::new();
        for (joint, p) in SITES.into_iter().chain([FRONT]) {
            // The thumb moves independently of the wrist.
            if joint > FIRST + 5 {
                continue;
            }
            let drawn = mirror(p, side);
            let site = limbs[joint - FIRST].place(drawn);
            sites.push(skin.nearest(site, drawn)?);
        }
        solve(&mut sites, width);
        sites.retain(|s| s.amount > 0.);
        Ok(sites)
    };
    let sites = [support(0)?, support(1)?];
    let gain = 0.12 * smooth(age, 18., 21.);
    let mut result = Vec::new();
    for (i, &p) in points.iter().enumerate() {
        if !region(i) || !(0.81..1.66).contains(&b.points[i][2]) {
            continue;
        }
        let mut d = add(lift(p, &sites[0], width), lift(p, &sites[1], width));
        if b.regions[i] == Region::Arm {
            let side = usize::from(b.points[i][0] < 0.);
            let j = FIRST + side * COUNT;
            d = add(
                d,
                round_arm(p, joints[j + 4].head_m, joints[j + 2].head_m, gain),
            );
        }
        if length(d) > 0. {
            result.push((i, d));
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Body, atlas::Atlas, body::DENSITY, math::dist, parse, skeleton::Reference};

    const PACK: &[u8] = include_bytes!("../../../../../assets/anatomy.fpsolid");

    // Check both ends of the unpressed bone. The shortest distances to skin
    // bound the extra breadth along the line joining the two epicondyles.
    fn margins(atlas: &Atlas<'_>, body: &Body) -> [f64; 2] {
        let arms = Arms::new(body);
        let skin = body.collider(&body.bind_frame()).unwrap();
        let mut least_cover = f64::INFINITY;
        let mut most_dent = 0_f64;
        let mut checked = [0; 2];
        for e in atlas
            .elements()
            .iter()
            .filter(|e| e.layer == "bone" && e.span.is_none() && Arms::hold(e.main_joint))
        {
            let joint = usize::from(e.main_joint) - FIRST;
            let side = joint / COUNT;
            let limb = &arms.limbs[side][joint % COUNT];
            let mesh = atlas.mesh(&e.id).unwrap();
            checked[side] += 1;
            let unpressed: Vec<_> = mesh.vertices.iter().map(|&p| limb.place(p)).collect();
            for (&p, &at) in mesh.vertices.iter().zip(&unpressed) {
                most_dent = most_dent.max(dist(at, arms.place(p, e.main_joint)));
            }
            if joint % COUNT == 2 {
                let elbow = body.joints[FIRST + side * COUNT + 4].head_m;
                let across = unit(cross([0., 1., 0.], sub(limb.head, elbow)));
                let ends = [-1., 1.].map(|dir| {
                    let distal = unpressed.iter().copied().filter(|&p| {
                        dist(p, elbow) < 0.05 * body.person.height_m / super::super::DRAWN
                    });
                    let lateral = |p| dir * dot(sub(p, elbow), across);
                    let end = distal
                        .max_by(|&a, &b| lateral(a).total_cmp(&lateral(b)))
                        .unwrap();
                    -skin.query(end).unwrap().signed_distance_m
                });
                least_cover = least_cover.min(ends[0] + ends[1]);
            }
        }
        assert_eq!(checked, [34, 34]);
        [least_cover, most_dent]
    }

    #[test]
    fn skin_preserves_elbow_breadth_without_crushing_shallow_bones() {
        let atlas = Atlas::open(PACK).unwrap();
        for who in [
            "28y woman 175cm 50kg",
            "28y woman 188cm 55kg 18% body fat",
            "28y man 160cm 45kg 7% body fat",
            "28y man 180cm 78kg",
            "26y woman 165cm 60kg",
            "39y man 190cm 135kg",
        ] {
            let body = Body::fit(&parse(who).unwrap()).unwrap();
            let [cover, dent] = margins(&atlas, &body);
            assert!(
                cover >= 0.004 && dent < 0.002,
                "{who} cover {cover} m, dent {dent} m"
            );
            assert!(body.report().mass_error_kg.abs() < 1e-8);
        }
    }

    #[test]
    fn unsupported_skin_would_cut_through_the_same_elbow() {
        let atlas = Atlas::open(PACK).unwrap();
        let mut b = Body::fit(&parse("28y woman 175cm 50kg").unwrap()).unwrap();
        let reference = Reference::new(b.shape, &b.person, b.basis).unwrap();
        b.vertices = b
            .shape
            .fit(b.basis, b.person.request.mass_kg / DENSITY)
            .unwrap();
        b.skeleton = reference.fit(b.shape, b.basis);
        b.joints = b.skeleton.joints(b.basis);
        let [cover, dent] = margins(&atlas, &b);
        assert!(cover < 0. && dent > 0.002, "cover {cover} m, dent {dent} m");
    }
}
