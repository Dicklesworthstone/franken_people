use super::*;
use crate::{Body, EXAMPLE_ADULT, EXAMPLE_CHILD, Pose, collider::closest, math::*, parse};
use std::f64::consts::TAU;

const PACK: &[u8] = include_bytes!("../../../../assets/anatomy.fpsolid");
/// Centre of the left hip on the reference form, and a radius that holds the ball but not the neck.
const HIP: Point = [0.091, 0.004, 0.940];
const BALL_M: f64 = 0.0243;
const BODIES: [&str; 5] = [
    EXAMPLE_ADULT,
    "26y woman 165cm 60kg",
    "40y man 178cm 130kg",
    "25y woman 175cm 48kg",
    EXAMPLE_CHILD,
];

fn gap(p: Point, v: &[Point], m: &Mesh) -> f64 {
    m.triangles
        .iter()
        .map(|t| dist(closest(p, t.map(|i| v[i as usize])).0, p))
        .fold(f64::INFINITY, f64::min)
}

/// Total solid angle of a closed surface around the point.
fn inside(p: Point, v: &[Point], m: &Mesh) -> bool {
    let total: f64 = m
        .triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| sub(v[i as usize], p));
            let (x, y, z) = (length(a), length(b), length(c));
            let flat = x * y * z + dot(a, b) * z + dot(b, c) * x + dot(c, a) * y;
            2. * dot(a, cross(b, c)).atan2(flat)
        })
        .sum();
    total.abs() > TAU
}

#[test]
fn hip_muscles_start_on_the_hip_bone() {
    let atlas = Atlas::open(PACK).unwrap();
    let muscles: Vec<_> = atlas
        .elements()
        .iter()
        .filter(|e| e.layer == "muscle" && e.main_joint == 0)
        .collect();
    assert_eq!(muscles.len(), 22);
    for desc in BODIES {
        let body = Body::fit(&parse(desc).unwrap()).unwrap();
        let fit = Registration::new(&body);
        for side in ["_L", "_R"] {
            let mesh = atlas.mesh(&format!("HIP_BONE{side}")).unwrap();
            let bone: Vec<_> = mesh.vertices.iter().map(|&p| fit.place(p, 0)).collect();
            for e in muscles.iter().filter(|e| e.id.ends_with(side)) {
                assert!(e.origin.is_some(), "{}", e.id);
                let start = fit.place(e.span.unwrap().1[0], 0);
                let off = gap(start, &bone, &mesh);
                assert!(off < 0.001, "{desc} {} {off} m", e.id);
            }
        }
    }
}

/// The largest radius of the ball against the smallest radius of the socket. This holds for
/// every direction the thigh can turn. Plain fitting is the control.
#[test]
fn the_ball_turns_freely_in_its_socket() {
    let atlas = Atlas::open(PACK).unwrap();
    let (femur, bone) = (
        atlas.mesh("FEMUR_L").unwrap(),
        atlas.mesh("HIP_BONE_L").unwrap(),
    );
    let ball: Vec<_> = femur
        .vertices
        .iter()
        .copied()
        .filter(|&p| dist(p, HIP) < BALL_M)
        .collect();
    assert!(ball.len() > 200, "{}", ball.len());
    let mut stuck = 0;
    for desc in BODIES {
        let body = Body::fit(&parse(desc).unwrap()).unwrap();
        let fit = Registration::new(&body);
        let centre = body.joints[2].head_m;
        let play = |thigh: &dyn Fn(Point) -> Point, hip: &dyn Fn(Point) -> Point| {
            let widest = ball
                .iter()
                .map(|&p| dist(thigh(p), centre))
                .fold(0., f64::max);
            let socket: Vec<_> = bone.vertices.iter().map(|&p| hip(p)).collect();
            (gap(centre, &socket, &bone) - widest) / widest
        };
        let even = play(&|p| fit.place(p, 2), &|p| fit.place(p, 0));
        assert!((0.05..0.12).contains(&even), "{desc} {even}");
        let (leg, trunk) = (crate::basis::Region::Leg, crate::basis::Region::Body);
        let plain = play(&|p| body.shape.map(leg, p), &|p| body.shape.map(trunk, p));
        stuck += usize::from(plain < 0.);
    }
    assert!(stuck >= 3, "{stuck}");
}

/// The neck reaches the front rim just below 100 degrees and overlaps it by 7 mm at 120. A real
/// pelvis tips back there. This rig keeps it still.
#[test]
fn the_neck_clears_the_rim_until_the_thigh_is_high() {
    let atlas = Atlas::open(PACK).unwrap();
    let (thigh, hip) = (
        atlas.element("FEMUR_L").unwrap(),
        atlas.element("HIP_BONE_L").unwrap(),
    );
    let (femur, bone) = (atlas.mesh(&thigh.id).unwrap(), atlas.mesh(&hip.id).unwrap());
    for desc in [EXAMPLE_ADULT, EXAMPLE_CHILD] {
        let body = Body::fit(&parse(desc).unwrap()).unwrap();
        let fit = Registration::new(&body);
        let (tb, hb) = (fit.bind(thigh, &femur), fit.bind(hip, &bone));
        for (name, angle, limit) in [
            ("hip", 0., 0.),
            ("hip", 90., 0.),
            ("hip", 120., 0.0075),
            ("hip_out", 45., 0.0015),
        ] {
            let mut pose = Pose::default();
            pose.set(&format!("left.{name}"), angle).unwrap();
            let frame = body.pose(&pose).unwrap();
            let (t, h) = (
                fit.pose(&tb, &frame).unwrap(),
                fit.pose(&hb, &frame).unwrap(),
            );
            for (p, _) in t
                .iter()
                .zip(&femur.vertices)
                .filter(|(_, rest)| (BALL_M..0.06).contains(&dist(**rest, HIP)))
                .filter(|(p, _)| inside(**p, &h, &bone))
            {
                let deep = gap(*p, &h, &bone);
                assert!(deep < limit, "{desc} {name}={angle} {deep} m");
            }
        }
    }
}

/// Widths of the pelvic canal in mm, and the angle under the pubic arch in degrees.
struct Canal {
    inlet: f64,
    depth: f64,
    spines: f64,
    sitting: f64,
    arch: f64,
}

fn canal(atlas: &Atlas, desc: &str) -> Canal {
    let body = Body::fit(&parse(desc).unwrap()).unwrap();
    let fit = Registration::new(&body);
    // Each point as drawn and as fitted, both in mm.
    let load = |id: &str| -> Vec<(Point, Point)> {
        let mesh = atlas.mesh(id).unwrap();
        let mm = |p: Point| p.map(|x| x * 1000.);
        (mesh.vertices.iter())
            .map(|&p| (mm(p), mm(fit.place(p, 0))))
            .collect()
    };
    let (bone, sacrum) = (load("HIP_BONE_L"), load("SACRUM"));
    // Distance between the two inner walls over the drawn points that `keep` selects.
    let width = |keep: &dyn Fn(Point) -> bool| {
        let x = (bone.iter().filter(|(q, _)| keep(*q)))
            .map(|(_, p)| p[0])
            .fold(f64::INFINITY, f64::min);
        assert!(x.is_finite());
        2. * x
    };
    let near = |a: f64, b: f64, r: f64| (a - b).abs() < r;
    let steps = |n: i32, f: &dyn Fn(f64) -> f64| (0..n).map(|k| f(f64::from(k))).fold(0., f64::max);
    let front = |q: Point| q[2] - q[1];
    let promontory = (sacrum.iter())
        .filter(|(q, _)| q[0].abs() < 8. && q[2] > 1018.)
        .min_by(|a, b| a.1[1].total_cmp(&b.1[1]))
        .unwrap()
        .1;
    let pubis = (bone.iter())
        .filter(|(q, _)| q[0] < 8. && q[1] < -30.)
        .max_by(|a, b| front(a.1).total_cmp(&front(b.1)))
        .unwrap()
        .1;
    // Lean of the inner edge of the lower pubic branch, seen from the front.
    let edge: Vec<_> = (0..9)
        .map(|k| {
            let z = 866. + 3. * f64::from(k);
            (bone.iter())
                .filter(|(q, _)| near(q[2], z, 2.) && q[1] < 12.)
                .map(|(_, p)| [p[2], p[0]])
                .min_by(|a, b| a[1].total_cmp(&b[1]))
                .unwrap()
        })
        .collect();
    let mean = |i: usize| edge.iter().map(|e| e[i]).sum::<f64>() / edge.len() as f64;
    let (z, x) = (mean(0), mean(1));
    let cross: f64 = edge.iter().map(|e| (z - e[0]) * (e[1] - x)).sum();
    let spread: f64 = edge.iter().map(|e| (e[0] - z).powi(2)).sum();
    Canal {
        // The ridge around the inlet rises from the pubis to the sacrum.
        inlet: steps(12, &|k| {
            let y = 5. * k - 20.;
            width(&|q| near(q[1], y, 3.) && near(q[2], 928. + 0.766 * (y + 49.), 6.))
        }),
        depth: dist([0., promontory[1], promontory[2]], [0., pubis[1], pubis[2]]),
        spines: width(&|q| near(q[2], 921., 11.) && q[1] > 30.),
        sitting: steps(8, &|k| {
            width(&|q| near(q[2], 868., 6.) && near(q[1], 14. + 3. * k, 3.))
        }),
        arch: 2. * (cross / spread).atan().to_degrees(),
    }
}

/// Mean and standard deviation from CT of 211 women and 181 men: Kolesova, Kolesovs and Vetra,
/// Anat Cell Biol 2017, 50(4), 265-274, table 1. Angles under the arch depend on how a study
/// draws the two lines, so only the difference between women and men is compared.
#[test]
fn pelvic_widths_match_measured_adults() {
    let atlas = Atlas::open(PACK).unwrap();
    let mut arches = vec![];
    for (desc, known) in [
        (
            "28y man 178cm 78kg",
            [[126.8, 7.0], [119.2, 10.2], [93.6, 8.4], [103.5, 9.3]],
        ),
        (
            "26y woman 165cm 60kg",
            [[135.0, 8.5], [124.6, 10.3], [112.2, 9.2], [123.9, 10.4]],
        ),
    ] {
        let c = canal(&atlas, desc);
        for (got, [mean, sd]) in [c.inlet, c.depth, c.spines, c.sitting].iter().zip(known) {
            assert!((got - mean).abs() < 2. * sd, "{desc}: {got} for {mean}");
        }
        arches.push(c.arch);
    }
    assert!(arches[1] - arches[0] > 15., "{arches:?}");
    // The skeletons of a young boy and girl do not differ yet.
    let [boy, girl] = ["6y boy 116cm 21kg", "6y girl 116cm 21kg"].map(|d| canal(&atlas, d));
    assert!((boy.sitting - girl.sitting).abs() < 2., "{}", girl.sitting);
}

/// Distances in mm between the left and right front spines of the hip bone, upper then lower:
/// median and standard deviation on CT of 30 men and 20 women, Arand et al., J Anat 2019,
/// 234(3), 376-383, table 1. Then the breadth of the rib cage at the mean height and weight of
/// that study: CT of 1,719 adults, Robinson et al., Front Bioeng Biotechnol 2024, 12, 1432911.
#[test]
fn hip_spines_and_ribs_match_measured_adults() {
    let atlas = Atlas::open(PACK).unwrap();
    let fitted = |desc: &str| Body::fit(&parse(desc).unwrap()).unwrap();
    for (desc, known) in [
        ("28y man 178cm 78kg", [[234.6, 16.8], [192.2, 10.6]]),
        ("26y woman 165cm 60kg", [[236.6, 14.7], [184.9, 12.4]]),
    ] {
        let body = fitted(desc);
        let fit = Registration::new(&body);
        for (muscle, [mean, sd]) in ["SARTORIUS_L", "RECTUS_FEMORIS_L"].iter().zip(known) {
            let start = atlas.element(muscle).unwrap().span.unwrap().1[0];
            let got = 2000. * fit.place(start, 0)[0];
            assert!((got - mean).abs() < sd, "{desc} {muscle}: {got} for {mean}");
        }
    }
    for (desc, mean, sd) in [
        ("35y man 178cm 88.3kg", 302.8, 21.9),
        ("35y woman 164cm 80.4kg", 275.4, 19.8),
    ] {
        let body = fitted(desc);
        let fit = Registration::new(&body);
        let got = (5..=10)
            .flat_map(|i| {
                let part = atlas.element(&format!("RIB_{i}_L")).unwrap();
                fit.bind(part, &atlas.mesh(&part.id).unwrap())
            })
            .map(|b| 2000. * b.rest_m[0])
            .fold(0., f64::max);
        assert!((got - mean).abs() < sd, "{desc}: {got} for {mean}");
    }
}
