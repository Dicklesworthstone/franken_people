//! What a relaxed joint does on its own: tissue that pulls it back, tissue that damps it and
//! the stop at the end of its range.
//!
//! Each number is a published mean of small groups of adults, or is marked as chosen. They are
//! not fitted to the person's age, size or strength.
use fs_ga::{Quat, Vec3};

/// Width of the soft band in front of the end of the range.
pub(crate) const BAND_RAD: f64 = 0.08;
/// Time in which the stop gives up its push. It makes the stop dull instead of springy.
const DULL_S: f64 = 0.002;

/// Where the numbers of a joint come from.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Source {
    pub joint: &'static str,
    pub elastic: &'static str,
    pub damping: &'static str,
}

const RIENER: &str = "Riener and Edrich 1999, 10 adults, as printed by Nakamura et al. 2018. \
    The other two leg joints stay at hip 30, knee 45, ankle 0 degrees";
const CHOSEN: &str = "chosen, no measurement found";

pub const SOURCES: [Source; 9] = [
    Source {
        joint: "hip",
        elastic: RIENER,
        damping: "read off a chart in Minetti et al. 2020, swinging leg of 12 men",
    },
    Source {
        joint: "knee",
        elastic: RIENER,
        damping: "Casabona et al. 2012, dropped shank of 10 adults",
    },
    Source {
        joint: "ankle",
        elastic: RIENER,
        damping: "Lee et al. 2014, 10 seated adults, small movements",
    },
    Source {
        joint: "hip_out and turnout",
        elastic: CHOSEN,
        damping: "same as the hip",
    },
    Source {
        joint: "trunk",
        elastic: "McGill, Seguin and Bennett 1994, 37 adults, from the tables of a 2022 review",
        damping: CHOSEN,
    },
    Source {
        joint: "neck",
        elastic: "PMC11247060, 6 adults lying down, mean of three zones",
        damping: CHOSEN,
    },
    Source {
        joint: "shoulder",
        elastic: CHOSEN,
        damping: "read off a chart in Minetti et al. 2020, swinging arm of 12 men",
    },
    Source {
        joint: "elbow",
        elastic: "Lin 2005 for 192 adults, cited by PMC10099160",
        damping: CHOSEN,
    },
    Source {
        joint: "wrist and forearm",
        elastic: "Formica et al. 2012, 10 adults",
        damping: CHOSEN,
    },
];

/// Pull of the tissue along one control.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Tissue {
    /// Newton metres per radian below and above zero.
    Even([f64; 2]),
    /// Below and above zero: stiffness at zero in Nm per degree, its growth per degree and the
    /// last measured angle. The stiffness stays constant from there on.
    Stiffening([[f64; 3]; 2]),
    /// Sum of `sign * exp(a + b * degrees)`, plus a constant, in Nm.
    Exponential(&'static [[f64; 3]], f64),
}

/// Moment along the control, stored energy and stiffness at an angle in radians.
pub(crate) type Pull = (f64, f64, f64);

impl Tissue {
    pub(crate) fn at(self, angle: f64) -> Pull {
        let deg = angle.to_degrees();
        let per_rad = 1_f64.to_degrees();
        match self {
            Self::Even(k) => {
                let k = k[usize::from(angle > 0.)];
                (-k * angle, 0.5 * k * angle * angle, k)
            }
            Self::Stiffening(sides) => {
                let [start, growth, last] = sides[usize::from(angle > 0.)];
                let x = deg.abs();
                let near = x.min(last);
                let rise = (growth * near).exp();
                let (moment, energy) = (
                    start / growth * (rise - 1.),
                    start / growth * ((rise - 1.) / growth - near),
                );
                let (k, past) = (start * rise, x - near);
                (
                    -(moment + k * past) * angle.signum(),
                    (energy + moment * past + 0.5 * k * past * past) / per_rad,
                    k * per_rad,
                )
            }
            Self::Exponential(terms, constant) => terms.iter().fold(
                (constant, -constant * angle, 0.),
                |(moment, energy, k), &[sign, a, b]| {
                    let push = sign * (a + b * deg).exp();
                    (
                        moment + push,
                        energy - push / (b * per_rad),
                        k - push * b * per_rad,
                    )
                },
            ),
        }
    }
}

const HIP: Tissue = Tissue::Exponential(
    &[
        [1., 1.4655 - 0.0034 * 45., -0.0750],
        [-1., 1.3403 - 0.0226 * 45., 0.0305],
    ],
    8.072,
);
const KNEE: Tissue = Tissue::Exponential(
    &[
        [1., 1.800 + 0.0217 * 30., -0.0352],
        [-1., -3.971 - 0.0128 * 30., 0.0495],
        [1., 2.220, -0.150],
    ],
    -4.820,
);
/// The source counts plantar flexion as positive. The rig counts dorsiflexion.
const ANKLE: Tissue = Tissue::Exponential(
    &[
        [-1., 2.1016 - 0.0176 * 45., 0.0843],
        [1., -7.9763 + 0.0008 * 45., -0.1949],
    ],
    1.792,
);

/// Tissue of one control, by its name without the side.
pub(crate) fn tissue(control: &str) -> Tissue {
    let per_deg = |low: f64, high: f64| Tissue::Even([low.to_degrees(), high.to_degrees()]);
    match control {
        "hip" => HIP,
        "knee" => KNEE,
        "ankle" => ANKLE,
        "hip_out" | "turnout" => Tissue::Even([5.; 2]),
        "spine" => Tissue::Stiffening([[0.1446, 0.0811, 22.], [0.234, 0.109, 16.]]),
        "lean" => Tissue::Stiffening([[0.2588, 0.1061, 20.]; 2]),
        "twist" => Tissue::Stiffening([[0.1125, 0.07245, 24.]; 2]),
        "neck" => per_deg(0.038, 0.044),
        "gaze" => per_deg(0.057, 0.057),
        "elbow" => Tissue::Even([2.4; 2]),
        "wrist" => Tissue::Even([1.021, 0.554]),
        "deviation" => Tissue::Even([1.245, 1.710]),
        "pronate" => Tissue::Even([0.186, 0.240]),
        // Shoulder, lateral lift and turn of the upper arm.
        _ => Tissue::Even([1.; 2]),
    }
}

/// Damping in N m s/rad, and the energy scale of the stop in joules.
pub(crate) fn damping_and_stop(link: &str) -> (f64, f64) {
    match link {
        "torso" => (3., 100.),
        "head" => (0.3, 20.),
        "upper_arm" => (0.4, 20.),
        "forearm" => (0.1, 10.),
        "hand" => (0.02, 3.),
        "thigh" => (2.2, 100.),
        "shank" => (0.18, 60.),
        _ => (0.34, 20.),
    }
}

/// The band in front of a stop, `left` radians before the end: push, energy, stiffness. It hardens
/// without bound towards the end, so that no weight gets past it. The last tenth goes on with the
/// stiffness reached there, because a single step may land behind the end.
pub(crate) fn band(left: f64, joules: f64) -> Pull {
    let deep = (BAND_RAD - left) / BAND_RAD;
    if deep <= 0. {
        return (0., 0., 0.);
    }
    let near = deep.min(0.9);
    let (room, past) = (1. - near, deep - near);
    let k = 2. / room.powi(3);
    let push = near * (2. - near) / (room * room);
    (
        joules * (push + k * past) / BAND_RAD,
        joules * (near * near / room + push * past + 0.5 * k * past * past),
        joules * k / (BAND_RAD * BAND_RAD),
    )
}

/// Damping of the stop itself.
pub(crate) fn dull(stiffness: f64) -> f64 {
    DULL_S * stiffness
}

/// Distance in radians from a turn to the end of an ellipsoidal range, and its gradient.
/// `lo` and `hi` are the ends along each axis.
pub(crate) fn room(c: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> (f64, [f64; 3]) {
    let ends: [f64; 3] = std::array::from_fn(|i| if c[i] > 0. { hi[i] } else { -lo[i] });
    // A joint with two axes has no third angle and no range for it.
    let share = |i: usize| if c[i] == 0. { 0. } else { c[i] / ends[i] };
    let r = (0..3).map(|i| share(i).powi(2)).sum::<f64>().sqrt();
    let n = c.iter().map(|x| x * x).sum::<f64>().sqrt();
    if n < 1e-9 {
        return (f64::INFINITY, [0.; 3]);
    }
    let slope = |i: usize| {
        if c[i] == 0. {
            return 0.;
        }
        c[i] / (n * r) - n * share(i) / (ends[i] * r.powi(3)) - c[i] / n
    };
    (n / r - n, std::array::from_fn(slope))
}

/// Torque on the child, in its own axes, from the gradient of an energy with respect to the
/// rotation vector `phi` of the joint.
pub(crate) fn torque(phi: Vec3, gradient: Vec3) -> Vec3 {
    let n = phi.norm();
    let beta = if n < 1e-4 {
        1. / 12.
    } else {
        (1. - 0.5 * n / (0.5 * n).tan()) / (n * n)
    };
    let once = phi.cross(gradient);
    (gradient - once.scale(0.5) + phi.cross(once).scale(beta)).scale(-1.)
}

pub(crate) fn quat(q: &[f64]) -> Quat {
    Quat {
        w: q[0],
        x: q[1],
        y: q[2],
        z: q[3],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_ga::{So3, So3Tangent};

    const ALL: [&str; 14] = [
        "hip",
        "knee",
        "ankle",
        "hip_out",
        "turnout",
        "spine",
        "lean",
        "twist",
        "neck",
        "gaze",
        "elbow",
        "wrist",
        "deviation",
        "pronate",
    ];

    #[test]
    fn moment_and_stiffness_are_slopes_of_the_stored_energy() {
        for name in ALL {
            let t = tissue(name);
            for deg in [-40., -21., -7., -1., 3., 11., 30., 80., 115.] {
                let (x, h) = (f64::to_radians(deg), 1e-5);
                let (moment, _, k) = t.at(x);
                let slope = -(t.at(x + h).1 - t.at(x - h).1) / (2. * h);
                let bend = -(t.at(x + h).0 - t.at(x - h).0) / (2. * h);
                assert!(
                    (slope - moment).abs() < 1e-4 * (1. + moment.abs()),
                    "{name} {deg}"
                );
                assert!((bend - k).abs() < 1e-3 * (1. + k.abs()), "{name} {deg}");
                assert!(k >= 0., "{name} {deg}: tissue must not push outwards");
            }
        }
    }

    #[test]
    fn published_values_come_back() {
        // Table of the trunk review, Nm per degree.
        for (control, deg, k) in [
            ("spine", 2., 0.29),
            ("spine", 10., 0.69),
            ("spine", 16., 1.34),
            ("spine", -6., 0.23),
            ("spine", -20., 0.73),
            ("lean", 14., 1.14),
            ("twist", -24., 0.64),
        ] {
            let got = tissue(control).at(f64::to_radians(deg)).2.to_radians();
            assert!((got / k - 1.).abs() < 0.03, "{control} {deg}: {got} {k}");
        }
        // Each leg joint is pushed away from the nearer end of its range.
        for (control, low, high) in [
            ("hip", -20., 120.),
            ("knee", 0., 130.),
            ("ankle", -45., 30.),
        ] {
            let at = |deg: f64| tissue(control).at(deg.to_radians()).0;
            assert!(
                at(low) > 0. && at(high) < 0.,
                "{control} {} {}",
                at(low),
                at(high)
            );
        }
    }

    #[test]
    fn a_stop_pushes_with_the_slope_of_its_energy_and_holds_any_weight() {
        for left in [0.079, 0.05, 0.02, 0.0085, 0.0075, 0., -0.01] {
            let (push, _, k) = band(left, 60.);
            let slope = (band(left - 1e-7, 60.).1 - band(left + 1e-7, 60.).1) / 2e-7;
            let bend = (band(left - 1e-7, 60.).0 - band(left + 1e-7, 60.).0) / 2e-7;
            assert!((slope / push - 1.).abs() < 1e-4, "{left}: {slope} {push}");
            assert!((bend / k - 1.).abs() < 1e-3, "{left}: {bend} {k}");
        }
        assert_eq!(band(0.081, 60.), (0., 0., 0.));
        // Falling 2 m with 110 kg does not get through one knee.
        assert!(band(0., 60.).1 > 110. * 9.8 * 1.5);
    }

    #[test]
    fn room_shrinks_to_zero_at_the_end_and_its_gradient_is_right() {
        let (lo, hi) = ([-0.35, -0.26, -0.44], [2.09, 0.79, 0.87]);
        assert!(room([2.09, 0., 0.], lo, hi).0.abs() < 1e-12);
        assert!(room([0., -0.2, 0.], lo, hi).0 - 0.06 < 1e-12);
        let (left, way) = room([0.5, -0.6, 0.], [-0.87, -1.3, 0.], [0.96, 1.3, 0.]);
        assert!(
            left > 0. && way.iter().all(|g| g.is_finite()),
            "two axes: {left} {way:?}"
        );
        let c = [1.4, 0.3, -0.2];
        let (_, g) = room(c, lo, hi);
        for i in 0..3 {
            let (mut a, mut b) = (c, c);
            a[i] += 1e-6;
            b[i] -= 1e-6;
            let slope = (room(a, lo, hi).0 - room(b, lo, hi).0) / 2e-6;
            assert!((slope - g[i]).abs() < 1e-6, "{i} {slope} {}", g[i]);
        }
    }

    #[test]
    fn torque_does_the_work_that_the_energy_loses() {
        // A made-up energy that depends on all three parts of the rotation vector.
        let energy = |p: Vec3| p.x * p.x + 0.5 * p.y * p.z + 2. * p.z * p.z + 0.3 * p.x;
        for phi in [
            Vec3::new(0.4, -1.1, 0.7),
            Vec3::new(-2., 1.2, 0.9),
            Vec3::new(1e-6, 0., 0.),
        ] {
            let gradient = Vec3::new(2. * phi.x + 0.3, 0.5 * phi.z, 0.5 * phi.y + 4. * phi.z);
            let t = torque(phi, gradient);
            let q = So3::exp(So3Tangent::new(phi)).unwrap();
            for (axis, got) in [
                (Vec3::new(1., 0., 0.), t.x),
                (Vec3::new(0., 1., 0.), t.y),
                (Vec3::new(0., 0., 1.), t.z),
            ] {
                let moved = |s: f64| {
                    let step = So3::exp(So3Tangent::new(axis.scale(s))).unwrap();
                    energy(q.compose(step).unwrap().log().angular)
                };
                let slope = -(moved(1e-5) - moved(-1e-5)) / 2e-5;
                assert!((slope - got).abs() < 1e-6, "{phi:?} {slope} {got}");
            }
        }
    }
}
