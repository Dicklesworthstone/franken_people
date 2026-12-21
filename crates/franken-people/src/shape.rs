//! A continuous, piecewise anatomical warp of the original Sculta stations.
//! Inputs and outputs of map() are metres. Authored reference stations use mm.
use crate::{
    Build, Error, Legs, Person, Point, Result, Sex,
    basis::{Basis, Region},
    math::{mix, volume},
};

#[derive(Clone, Copy)]
pub(crate) struct Shape {
    form: &'static crate::form::Form,
    pub(crate) adult: f64,
    stocky: f64,
    slender: f64,
    height: f64,
    build: Build,
    juvenile: f64,
    female: f64,
    hip: f64,
    shoulder: f64,
    head: f64,
    athletic: f64,
    adipose: f64,
    senior: f64,
    pub(crate) transverse: f64,
}

pub(crate) fn smooth(x: f64, a: f64, b: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn bump(x: f64, c: f64, w: f64) -> f64 {
    let v = (x - c) / w;
    (-v * v).exp()
}
fn lerp(a: f64, b: f64, w: f64) -> f64 {
    a + (b - a) * w
}

impl Shape {
    pub(crate) fn new(person: &Person, muscle: f64, basis: &'static Basis) -> Self {
        let r = &person.request;
        let age = r.age_years;
        // Dimensionless size of the requested volume at the authoring scale.
        // This is fixed during the root solve. It is not a health category.
        let scaled_mass = r.mass_kg * (1.8/person.height_m).powi(3);
        let adult=smooth(age,12.,19.);
        // Separate early head growth from the later change in shoulder and hip breadth.
        let juvenile = (0.68 * ((3.5 - age) * 0.14).exp() + 0.32 * smooth(age, 16., 4.))
            * smooth(age, 19., 12.);
        let female = f64::from(r.sex == Sex::Female) * smooth(age, 7., 18.);
        let head = 1. + 0.57 * juvenile + 0.024 * female;
        let hip = 940. - 116. * juvenile
            + match r.legs {
                Legs::Short => -51.,
                Legs::Average => 0.,
                Legs::Long => 51.,
            }
            - r.build.torso * 20.;
        let shoulder = 1800. - 232. * head - 98. * (1. + 0.12 * juvenile);
        let adipose = r
            .body_fat_percent
            .map(|f| ((f - 20. - 8. * female) / 24.).clamp(-0.78, 1.35) * smooth(age, 18., 21.))
            .unwrap_or(0.);
        Self {
            form: &basis.forms[usize::from(r.sex == Sex::Female)],
            adult,
            stocky:adult*smooth(scaled_mass,91.,140.),
            slender:adult*smooth(scaled_mass,68.,46.),
            height: person.height_m,
            build: r.build,
            juvenile,
            female,
            hip,
            shoulder,
            head,
            athletic: (muscle - 0.5) * 2.,
            adipose,
            senior: smooth(age, 42., 86.),
            transverse: 1.,
        }
    }

    pub(crate) fn map(&self, region: Region, p: Point) -> Point {
        let section = self.form.at(region, p.map(|a| a * 1000.), self.adult);
        let [x, y, z] = section.point_mm;
        let measured = section.weight;
        let w = self.build;
        let s = self.transverse;
        let j = self.juvenile;
        let f = self.female;
        let h = self.head;
        let chest = bump(z, 1334., 140.);
        let waist = bump(z, 1120., 119.);
        let hip = bump(z, 913., 137.);
        let shoulder = smooth(z, 1290., 1460.) * smooth(z, 1550., 1480.);
        let neck = smooth(z, 1470., 1545.);
        let shoulder_width =
            1. + 0.117 * w.shoulders - 0.096 * f - 0.041 * j + 0.048 * self.athletic;
        let pelvis_width = 1. + 0.098 * w.hips + 0.036 * f * (1. - measured);
        let neck_width = h * (1. + 0.148 * w.neck - 0.065 * f - 0.16 * j);
        let waist_width = 0.162 * w.waist - 0.006 * f + 0.068 * j + 0.061 * self.adipose;
        let chest_width = 0.116 * w.chest + 0.044 * self.athletic - 0.059 * f * (1. - measured);
        // The acromion does not shrink in proportion to an underfilled
        // abdomen. Leave clearance for the adducted arm on a broader trunk.
        let shoulder_location = 187. * (shoulder_width + 0.52 * (s - 1.))
            + 23.*self.slender + 18.*self.stocky;
        let leg_length = self.hip / 940.;
        let ankle = 76. * (1. - 0.072 * j);
        let leg_z = if z <= 76. {
            z * ankle / 76.
        } else {
            ankle + (z - 76.) * (self.hip - ankle) / 864.
        };
        let z_body = if z < 940. {
            leg_z
        } else if z < 1470. {
            self.hip + (z - 940.) * (self.shoulder - self.hip) / 530.
        } else {
            let a = self.shoulder + (z - 1470.) * (1800. - 232. * h - self.shoulder) / 98.;
            lerp(a, 1800. - (1800. - z) * h, smooth(z, 1470., 1568.))
        };
        let bulk = lerp(s, 1. + (s - 1.) * 0.41, neck);
        let base = 1. + 0.09 * j;
        // The two axes respond differently as posterior support is removed
        // from a supine contour. Keep waist, costal margin and pelvis distinct.
        let upright = measured*(0.047+0.028*f)*bump(z,1134.,171.)
            + self.adult*(0.036+0.026*f)*bump(z,970.,103.);
        let lateral_bulk=bulk+(s-1.)*(0.34*section.response-
            self.stocky*0.29*smooth(z,800.,960.)*smooth(z,1450.,1230.));
        let sagittal_bulk=bulk+(s-1.)*section.response;
        let breadth =
            (base + chest_width * chest + waist_width * waist + (pelvis_width - 1.) * hip-upright)
                * (1. + (shoulder_width - 1.) * shoulder);
        let depth = base
            + waist_width * waist
            + chest_width * chest
            + 0.041 * self.adipose * bump(z,1160.,184.) + upright
            + (0.096 * w.hips - 0.008 * f) * hip;
        let front=smooth(y, -4., -80.);
        let belly = -(10. * self.adipose + 13. * j + 4. * self.senior)
            * bump(z,1114.,161.) * front;
        let thorax = -(22. * f) * bump(z, 1312., 66.) * bump(x.abs(), 80., 64.) * front;
        let upper=measured*(1.-f)*(6.+5.*self.athletic)
            *bump(z,1357.,62.)*bump(x.abs(),83.,63.)*front;
        let seat=self.adult*bump(z,890.,106.)*smooth(y,12.,87.)
            *((15.+9.*f)*bump(x.abs(),92.,67.)-8.*bump(x,0.,20.));
        // Leave space for the humerus below the glenoid, including a
        // fitted arm in adduction. Keep the clavicle and shoulder independent.
        let axilla = (22. + 14. * j - 10. * measured)
            * smooth(z, 1020., 1250.)
            * smooth(z, 1470., 1338.)
            * smooth(x.abs(), 0., 180.);
        let torso = [
            x * lateral_bulk * lerp(breadth, neck_width, neck) - x.signum() * axilla,
            (y * lerp(depth, neck_width, neck) + belly + thorax-upper+seat) * sagittal_bulk,
            z_body,
        ];
        let out = match region {
            Region::Head => {
                let chin = smooth(z, 1640., 1585.) * smooth(z, 1568., 1592.);
                let brow = bump(z, 1697., 10.);
                let mid = smooth(-y, 33., 85.);
                let nose = bump(z, 1650., 24.) * bump(x, 0., 18.);
                let face = [
                    x * h * (1. - (0.062 * f + 0.066 * j) * chin),
                    h * (y + mid
                        * (nose * (3.7 * f + 6.5 * j)
                            + brow * (1.5 * f + 2. * j)
                            + chin * 1.6 * j)),
                    1800. - (1800. - z) * h + mid * (0.9 * f + 2.4 * j) * chin,
                ];
                mix(torso, face, smooth(z, 1567., 1595.))
            }
            Region::Body => torso,
            Region::Leg | Region::Foot => {
                let upper = bump(z, 728., 172.);
                let lower = bump(z, 317., 109.);
                let foot = smooth(z, 159., 62.);
                let local = 1.
                    + 0.14 * w.thigh * upper
                    + 0.161 * w.calf * lower
                    + self.athletic * (0.06 * upper + 0.051 * lower)
                    + f * (0.043 * upper - 0.046 * lower - 0.026 * bump(z, 501., 54.))
                    + 0.08 * j;
                // Keep femoral heads inside their sockets and preserve a gap
                // between medial surfaces even when diameter increases.
                let center = (91. + 10. * smooth(z, 940., 76.)) * x.signum();
                let breadth = (1. + (s - 1.) * 0.72) * local * (1. - 0.06 * f * upper);
                let center_scale = lerp(
                    breadth,
                    1. + (s - 1.) * 0.55 + 0.04 * f,
                    smooth(z, 780., 430.),
                );
                let hip_flare=self.adult * (0.026+0.07*f+0.032*self.stocky)
                    *bump(z,808.,100.)*smooth(x.abs(),87.,159.);
                let vx = (center * center_scale + (x - center) * breadth)*(1.+hip_flare);
                let vy = y * lerp(
                    (s + (s - 1.) * section.response) * local,
                    1. + 0.056 * j + 0.08 * (s - 1.) - 0.034 * f,
                    foot,
                );
                mix([vx, vy+seat*bulk, leg_z], torso, smooth(z, 772., 938.))
            }
            Region::Arm => {
                let len = (1. + 0.109 * w.arms - 0.066 * j - 0.019 * f)
                    * (1. + 0.095 * (leg_length - 1.));
                let line = if z > 1183. {
                    187. + (1470. - z) * 132. / 287.
                } else if z > 930. {
                    319. + (1183. - z) * 104. / 253.
                } else {
                    423. + (930. - z) * 0.23
                };
                let hand = smooth(z, 997., 905.);
                let width = lerp(
                    (1. + (s - 1.) * 0.75) * (1. + 0.106 * self.athletic - 0.068 * f + 0.056 * j),
                    (1. - 0.056 * f + 0.088 * j) * (1. + (s - 1.) * 0.24),
                    hand,
                );
                let center = shoulder_location + (line - 187.) * len;
                let cx = x.signum() * center + (x - x.signum() * line) * width;
                let cy = lerp(-14., 9., smooth(z, 930., 1183.));
                let arm = [cx, cy + (y - cy) * width, self.shoulder + (z - 1470.) * len];
                let mut out = mix(
                    arm,
                    torso,
                    smooth(z, 1325., 1488.) * smooth(x.abs(), 239., 135.),
                );
                out[0] += 17. * x.signum();
                out
            }
        };
        out.map(|a| a * (self.height / 1800.))
    }

    /// All transverse changes are affine in the unknown scale. With fixed
    /// vertical coordinates, signed volume is a quadratic in that scale.
    /// Form the coefficients at three independent scale settings and solve
    /// the bracketed scalar equation without remeshing for each iteration.
    pub(crate) fn fit(&mut self, b: &Basis, target: f64) -> Result<Vec<Point>> {
        let generate = |s: f64| {
            let shape = Self {
                transverse: s,
                ..*self
            };
            b.points
                .iter()
                .zip(&b.regions)
                .map(|(&p, &r)| shape.map(r, p))
                .collect::<Vec<_>>()
        };
        let scale_min = 0.69;
        let scale_max = 1.55;
        let lo = generate(scale_min);
        let hi = generate(scale_max);
        let at = |t| {
            lo.iter()
                .zip(&hi)
                .map(|(&a, &b)| mix(a, b, t))
                .collect::<Vec<_>>()
        };
        let a = volume(&lo, &b.faces);
        let c = volume(&hi, &b.faces);
        let mid = volume(&at(0.5), &b.faces);
        let quad = 2. * (a + c - 2. * mid);
        let slope = c - a - quad;
        if !(a..=c).contains(&target) || slope <= 0. || slope + 2. * quad <= 0. {
            return Err(Error::new(
                "infeasible",
                format!(
                    "Requested volume {target:.5} m³ is outside the monotone fit [{a:.5}, {c:.5}] m³"
                ),
                "Check mass and height units or reduce extreme shape settings.",
            ));
        }
        let mut left = 0.;
        let mut right = 1.;
        for _ in 0..52 {
            let t = (left + right) * 0.5;
            if a + t * (slope + quad * t) < target {
                left = t
            } else {
                right = t
            }
        }
        let t = (left + right) * 0.5;
        self.transverse = lerp(scale_min, scale_max, t);
        Ok(at(t))
    }
}
