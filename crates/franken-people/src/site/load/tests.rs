use super::*;
use crate::site::{Correspondence, PatchRegion, PatchSide, SurfaceId};
use serde_json::json;

const PLANE: [Point; 3] = [[0., 0., 0.], [2., 0., 0.], [0., 1., 0.]];
const INTERIOR: Point = [0.125, 0.25, 0.625];

fn close(a: Point, b: Point) {
    for (x, y) in a.into_iter().zip(b) {
        assert!((x - y).abs() < 1e-12, "{a:?} != {b:?}");
    }
}

fn fixture(weights: Point, reflected: bool) -> MaterialSite {
    MaterialSite {
        schema: "test".into(),
        surface: SurfaceId {
            model: "triangle".into(),
            basis_sha256: String::new(),
            topology_sha256: String::new(),
            fit_id: "synthetic".into(),
        },
        id: "plane".into(),
        primitive: 0,
        triangle: 0,
        vertices: if reflected { [0, 2, 1] } else { [0, 1, 2] },
        barycentric: weights,
        side: if reflected {
            PatchSide::Right
        } else {
            PatchSide::Left
        },
        region: PatchRegion::Body,
        correspondence: Correspondence::Unestablished,
        uncertainty_m: None,
    }
}

#[test]
fn no_normal_on_a_collapsed_patch() {
    let line = [[0.; 3], [1., 2., 3.], [2., 4., 6.]];
    for collapsed in [line, [[0.; 3]; 3], [PLANE[0], PLANE[0], PLANE[1]]] {
        assert!(SiteFrame::new(collapsed, INTERIOR, PLANE).is_err());
        assert!(SiteFrame::new(PLANE, INTERIOR, collapsed).is_err());
    }
    let compressed = [[0.; 3], [0., 1., 0.], [-1.5, 0., 0.]];
    assert_eq!(
        SiteFrame::new(compressed, INTERIOR, PLANE).unwrap().stretch,
        [0.5, 1.5]
    );
}

#[test]
fn changing_charts_on_a_motionless_surface_cannot_do_work_on_it() {
    let mut patch = SiteFrame::new(PLANE, INTERIOR, PLANE).unwrap();
    patch
        .differentiate(INTERIOR, [[0.; 3]; 3], [0., 1.])
        .unwrap();
    let load = AppliedLoad {
        force_n: [2., 3., 0.],
        origin_m: [0.; 3],
        offset: Some(ProxyOffset {
            local_m: [0., 0., 0.01],
            rate_m_s: [0.; 3],
        }),
        query_weight_rates_s_inv: Some([-1., 1., 0.]),
    };
    let result = distribute(
        &fixture(INTERIOR, false),
        &patch,
        0.,
        "static",
        load,
        json!({}),
    )
    .unwrap();
    close(result.couple_nm, [-0.03, 0.02, 0.]);
    let power = result.power.unwrap();
    close(power.sliding_m_s, [2., 0., 0.]);
    close(power.material_m_s, [0.; 3]);
    assert_eq!(
        (power.proxy_w, power.vertex_w, power.query_only_w),
        (0., 0., 4.)
    );
}

#[test]
fn resultant_moment_and_power_transform_with_their_correct_parities() {
    let omega = [1., -2., 3.];
    let speed = [0.2, -0.1, 0.3];
    let force = [4., -7., 9.];
    let normal = [0., 0., 1.];
    let position = add(blend(PLANE, INTERIOR), mul(normal, 0.02));
    let rate = add(add(speed, cross(omega, position)), mul(normal, 0.003));
    let local = ProxyOffset {
        local_m: [0., 0., 0.02],
        rate_m_s: [0., 0., 0.003],
    };
    // x,z,-y has determinant +1. Reversing just X needs reversed
    // winding and a sign on angular velocity and moment.
    for kind in 0..3 {
        let mirror = kind == 2;
        let polar = |[x, y, z]: Point| match kind {
            0 => [x, y, z],
            1 => [x, z, -y],
            _ => [-x, y, z],
        };
        let axial = |p| mul(polar(p), if mirror { -1. } else { 1. });
        let mut vertices = PLANE.map(polar);
        let mut velocities = PLANE.map(|p| polar(add(speed, cross(omega, p))));
        let mut b = INTERIOR;
        if mirror {
            vertices.swap(1, 2);
            velocities.swap(1, 2);
            b.swap(1, 2);
        }
        let site = fixture(b, mirror);
        let mut patch = SiteFrame::new(vertices, b, vertices).unwrap();
        patch.differentiate(b, velocities, [0., 0.1]).unwrap();
        close(patch.normal, polar(normal));
        close(patch.motion.as_ref().unwrap().angular_rad_s, axial(omega));
        for origin in [[0.; 3], [-0.3, 0.5, 1.4]] {
            let load = AppliedLoad {
                force_n: polar(force),
                origin_m: polar(origin),
                offset: Some(local),
                query_weight_rates_s_inv: None,
            };
            let record = distribute(&site, &patch, 0., "moving", load, json!({})).unwrap();
            close(record.point_m, polar(position));
            close(record.resultant_n, polar(force));
            close(record.moment_nm, axial(cross(sub(position, origin), force)));
            close(record.couple_nm, axial(cross(mul(normal, 0.02), force)));
            let work = record.power.unwrap();
            close(work.proxy_m_s, polar(rate));
            assert!((work.proxy_w - dot(rate, force)).abs() < 1e-12);
            assert!(
                (work.vertex_w + work.couple_w + work.offset_change_w - work.proxy_w).abs() < 1e-12
            );
        }
    }
}
