//! Site factors that bring fitted girths to those of surveyed people of the same sex,
//! height and weight.
//!
//! The authored sections carried arms 16 to 34 percent too thick and necks up to 15 percent
//! too thin. Each row below is a log factor and its slope against log mass for height. They
//! were solved together on 18 adults and 8 children, because one body mass ties the sites
//! to each other. Upper arms come from NHANES 2011-12 and 2017-18, the rest from ANSUR II.
//! Knees, ankles and wrists were read from ten adults afterwards. They hold too little volume
//! to move the other sites.
//! The factors do not depend on the unknown transverse scale, so mass still closes exactly.
use crate::shape::{bump, smooth};

/// Upper arm, forearm, neck, chest, thigh, calf, outer deltoid, knee, ankle and wrist.
type Row = [[f64; 2]; 10];

const MAN: Row = [
    [-0.1544, 0.2038],
    [0.0692, -0.0479],
    [0.0988, 0.2026],
    [-0.0710, -0.0541],
    [0.0161, 0.0536],
    [0.0159, -0.0750],
    [-0.3994, -0.2028],
    [0.0460, -0.0600],
    [-0.0180, -0.1300],
    [0.0950, -0.0800],
];
const WOMAN: Row = [
    [-0.2283, 0.2730],
    [0.0928, -0.0485],
    [0.1009, 0.1274],
    [-0.1206, -0.0354],
    [0.0258, 0.0949],
    [0.0326, -0.0603],
    [-0.3214, -0.4550],
    [0.0710, 0.0000],
    [-0.0550, -0.0600],
    [0.0700, -0.0400],
];
/// The upper arm is the only one of these girths surveyed in children.
const CHILD_ARM: [f64; 2] = [-0.1944, -0.0779];

#[derive(Clone, Copy)]
pub(crate) struct Girth {
    pub(crate) arm: f64,
    pub(crate) forearm: f64,
    pub(crate) neck: f64,
    pub(crate) chest: f64,
    pub(crate) thigh: f64,
    pub(crate) calf: f64,
    pub(crate) cap: f64,
    pub(crate) knee: f64,
    pub(crate) ankle: f64,
    pub(crate) wrist: f64,
}

impl Girth {
    /// `scaled_mass` is the mass in kilograms at a height of 1.8 m. Survey averages say
    /// nothing about a lean, trained build. `developed` fades the upper body out and gives
    /// the thigh its share of the muscle.
    pub(crate) fn new(
        female: bool,
        age: f64,
        adult: f64,
        scaled_mass: f64,
        developed: f64,
    ) -> Self {
        let row = if female { &WOMAN } else { &MAN };
        let heavy = (scaled_mass / 78.).ln().clamp(-0.5, 0.6);
        let grown = |k: usize| adult * (row[k][0] + row[k][1] * heavy);
        let stout = (scaled_mass / 72.).ln().clamp(-0.4, 0.4);
        let young = (1. - adult)
            * (1. - 0.3 * smooth(age, 12., 17.))
            * (CHILD_ARM[0] + CHILD_ARM[1] * stout);
        let upper = 1. - developed;
        Self {
            arm: (upper * (grown(0) + young)).exp(),
            forearm: grown(1).exp(),
            // Past a stocky build the throat would swell below a jaw that does not.
            neck: (adult * (row[2][0] + row[2][1] * heavy.min(0.2))).exp(),
            chest: (upper * grown(3)).exp(),
            thigh: (grown(4) + 0.05 * developed).exp(),
            calf: grown(5).exp(),
            cap: (upper * grown(6)).exp(),
            knee: grown(7).exp(),
            ankle: grown(8).exp(),
            wrist: grown(9).exp(),
        }
    }

    /// Factor at a height on the hanging arm, in authored millimetres. The hand keeps its size.
    pub(crate) fn along_arm(&self, z: f64) -> f64 {
        let limb = self.forearm + (self.arm - self.forearm) * smooth(z, 1110., 1255.);
        1. + (limb - 1.) * smooth(z, 935., 1040.) + (self.wrist - 1.) * bump(z, 945., 45.)
    }

    /// Factor at a height on the leg.
    pub(crate) fn along_leg(&self, z: f64) -> f64 {
        1. + (self.thigh - 1.) * bump(z, 728., 172.)
            + (self.calf - 1.) * bump(z, 317., 109.)
            + (self.knee - 1.) * bump(z, 525., 70.)
            + (self.ankle - 1.) * bump(z, 117., 45.)
    }

    /// Factor on the neck. It ends below the jaw, whose width follows the face.
    pub(crate) fn along_neck(&self, z: f64) -> f64 {
        1. + (self.neck - 1.) * smooth(z, 1606., 1552.)
    }

    /// Factor on the outer deltoid, `out` millimetres beyond the axis of the arm.
    pub(crate) fn deltoid(&self, out: f64, z: f64) -> f64 {
        1. + (self.cap - 1.) * smooth(out, 0., 40.) * smooth(z, 1270., 1385.)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Body, parse};

    /// Survey mean and standard deviation in centimetres at each body's sex, height and
    /// weight. None of these bodies was used to solve the table.
    #[test]
    fn girths_match_surveyed_people_of_the_same_size() {
        const SITES: [&str; 7] = [
            "left.upper_arm_m",
            "neck_m",
            "chest_m",
            "left.thigh_m",
            "left.calf_m",
            "left.ankle_m",
            "left.wrist_m",
        ];
        let grown = [
            (
                "35y man 173cm 70kg",
                [
                    [30.9, 1.6],
                    [37.4, 1.2],
                    [96.6, 2.8],
                    [56.3, 1.8],
                    [36.4, 1.4],
                    [21.8, 0.9],
                    [16.9, 0.6],
                ],
            ),
            (
                "28y man 183cm 92kg",
                [
                    [35.1, 1.8],
                    [40.2, 1.5],
                    [108.0, 3.2],
                    [64.1, 2.2],
                    [40.0, 1.6],
                    [23.5, 1.0],
                    [18.0, 0.6],
                ],
            ),
            (
                "35y woman 160cm 54kg",
                [
                    [26.3, 1.4],
                    [31.0, 1.0],
                    [85.3, 3.7],
                    [54.6, 1.9],
                    [34.2, 1.5],
                    [20.3, 1.0],
                    [14.8, 0.5],
                ],
            ),
            (
                "28y woman 170cm 68kg",
                [
                    [28.9, 1.5],
                    [32.8, 1.1],
                    [92.6, 4.1],
                    [60.5, 2.1],
                    [37.2, 1.6],
                    [21.8, 1.1],
                    [15.7, 0.5],
                ],
            ),
        ];
        for (who, want) in grown {
            let b = Body::fit(&parse(who).unwrap()).unwrap();
            let v = b.measure(false).unwrap().values;
            for (site, [mean, sd]) in SITES.iter().zip(want) {
                let got = 100. * v[*site].unwrap();
                assert!((got - mean).abs() < sd, "{who} {site} {got:.1} {mean}");
            }
        }
        for (who, [mean, sd]) in [
            ("7y boy 122cm 23kg", [18.0, 0.8]),
            ("9y girl 134cm 30kg", [20.4, 0.7]),
            ("14y girl 160cm 50kg", [24.2, 1.0]),
            ("17y boy 175cm 67kg", [29.0, 1.3]),
        ] {
            let b = Body::fit(&parse(who).unwrap()).unwrap();
            let got = 100. * b.measure(false).unwrap().values["left.upper_arm_m"].unwrap();
            assert!((got - mean).abs() < sd, "{who} {got:.1} {mean}");
        }
    }
}
