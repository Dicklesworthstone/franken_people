//! A continuous, piecewise anatomical warp of the original Sculta stations.
//! Inputs and outputs of map() are metres. Authored reference stations use mm.
use crate::{
    Build, Error, Legs, Person, Point, Result, Sex,
    basis::{Basis, Region},
    body::DENSITY,
    face::{CORNEAL_RISE, EYE_CENTRE, Face, GLOBE_RADIUS, Head},
    girth::Girth,
    math::{add, length, mix, mul, sub, volume},
};

/// How far the outer end of an adult's shoulder lies below a level shoulder line, in mm at a
/// stature of 1800.
const SHOULDER_DROP: f64 = 28.;

#[derive(Clone, Copy)]
pub(crate) struct Shape {
    form: &'static crate::form::Form,
    pub(crate) adult: f64,
    pub(crate) stocky: f64,
    pub(crate) slender: f64,
    height: f64,
    build: Build,
    juvenile: f64,
    female: f64,
    hip: f64,
    shoulder: f64,
    head: f64,
    athletic: f64,
    pub(crate) developed: f64,
    adipose: f64,
    senior: f64,
    orbital_hollow: f64,
    pub(crate) transverse: f64,
    /// How clearly bones show through the skin.
    lean: f64,
    girth: Girth,
    pub(crate) face: Face,
}

pub(crate) fn smooth(x: f64, a: f64, b: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub(crate) fn bump(x: f64, c: f64, w: f64) -> f64 {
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
        let scaled_mass = r.mass_kg * (1.8 / person.height_m).powi(3);
        let adult = smooth(age, 18., 21.);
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
        let adipose = r
            .body_fat_percent
            .map(|f| ((f - 20. - 8. * female) / 24.).clamp(-0.78, 1.35) * smooth(age, 18., 21.))
            .unwrap_or(0.);
        let developed = adult
            * smooth(muscle, 0.68, 0.995)
            * smooth(scaled_mass, 55., 89.)
            * (1. - 0.53 * adipose.max(0.));
        let shoulder = 1800. - 232. * head - 98. * (1. + 0.12 * juvenile) - 16. * developed;
        let mut out = Self {
            form: &basis.forms[usize::from(r.sex == Sex::Female)],
            adult,
            stocky: adult * smooth(scaled_mass, 91., 140.),
            slender: adult * smooth(scaled_mass, 68., 46.),
            height: person.height_m,
            build: r.build,
            juvenile,
            female,
            hip,
            shoulder,
            head,
            athletic: (muscle - 0.5) * 2.,
            developed,
            adipose,
            senior: smooth(age, 42., 86.),
            orbital_hollow: smooth(age, 20., 64.)
                * (1. + 0.45 * smooth(scaled_mass, 70., 47.) - 0.28 * adipose),
            transverse: 1.,
            lean: adult
                * 1.1
                * smooth(scaled_mass, 122., 62.)
                * (1. - 0.2 * female)
                * (1. - 0.35 * developed)
                * (1. - 0.55 * adipose).max(0.2),
            girth: Girth::new(r.sex == Sex::Female, age, adult, scaled_mass, developed),
            face: Face::AUTHORED,
        };
        let head = Head {
            sex: r.sex,
            height_m: person.height_m,
            mass_kg: r.mass_kg,
            adult,
            seed: r.face,
        };
        out.face = Face::new(&head, |&face, p| {
            let shape = Self { face, ..out };
            shape
                .map(Region::Head, p.map(|a| a * 0.001))
                .map(|a| a * 1000.)
        });
        out
    }

    /// The same person at another mass and with average soft tissue, already fitted.
    pub(crate) fn at_mass(&self, person: &Person, kg: f64, basis: &'static Basis) -> Result<Self> {
        let mut person = person.clone();
        let r = &mut person.request;
        r.mass_kg = kg;
        (r.body_fat_percent, r.muscularity) = (None, None);
        (r.build.chest, r.build.waist, r.build.thigh, r.build.calf) = (0., 0., 0., 0.);
        let mut out = Self::new(&person, 0.5, basis);
        (out.shoulder, out.face) = (self.shoulder, self.face);
        out.fit(basis, kg / DENSITY)?;
        Ok(out)
    }

    /// The same body at this mass, without the breadth that soft tissue alone takes from its
    /// trunk. The bones under slim flanks are no narrower.
    pub(crate) fn frame(mut self, kg: f64, basis: &'static Basis) -> Result<Self> {
        (self.girth.hips, self.girth.waist, self.girth.corner) = (0., 0., 0.);
        self.fit(basis, kg / DENSITY)?;
        Ok(self)
    }

    fn orbit_scale(&self) -> f64 {
        self.head * (1. + 0.026 * self.female + 0.115 * self.juvenile)
    }

    /// Fitted millimetres per authored millimetre at the globe.
    pub(crate) fn eye_scale(&self) -> f64 {
        self.height / 1.8 * self.orbit_scale()
    }

    /// Deform the same volumes on the inspection shell, portrait solids
    /// and their joint axes. Preserve an unbroken chart at the eyelids.
    fn cranial(&self, p: Point, neck: Point, authored: Point) -> Point {
        let mut centre = EYE_CENTRE;
        centre[0] = centre[0].copysign(authored[0]);
        let distance = length(sub(authored, centre));
        if distance >= 27. {
            return self.planes(p, neck, authored);
        }
        // Fitting the brow point by point over the eye tilts a neutral
        // cornea up by as much as 12 degrees. Preserve the solved pupil
        // position, but scale all three eye axes alike about that point.
        // Use this same map for the lid, tear line and closing poses.
        // The neutral pupil was drawn at -80.68 mm in the fitting
        // chart. Seat the pole there, carrying the pivot back with it.
        // Anchoring the inside of the globe would move the visible
        // pupil forward by the increase in radius and cap height.
        let anchor = [centre[0], -80.68, centre[2]];
        let pole = [
            centre[0],
            centre[1] - GLOBE_RADIUS - CORNEAL_RISE,
            centre[2],
        ];
        let eye = self.planes(add(anchor, self.face.shift(anchor)), neck, anchor);
        let scale = self.orbit_scale();
        let rigid = add(eye, mul(sub(authored, pole), scale));
        // Carry the globe, lid banks and the tear lines together. Past
        // the folds blend back into the surrounding socket, brow and cheek.
        if distance <= 16.5 {
            return rigid;
        }
        mix(
            rigid,
            self.planes(p, neck, authored),
            smooth(distance, 16.5, 27.),
        )
    }

    fn planes(&self, [x, y, z]: Point, neck: Point, authored: Point) -> Point {
        let (h, f, j) = (self.head, self.female, self.juvenile);
        let r = x.abs();
        let anterior = smooth(y, 3., -72.);
        let plane = smooth(y, -24., -84.);
        let side = smooth(r, 17., 58.);
        let fullness = self.stocky * 0.72 + 0.36 * self.adipose - 0.24 * self.slender;
        let chin = bump(z, 1588., 22.) * anterior;
        let angle = bump(z, 1610., 28.) * smooth(y, 41., -33.);
        let cheek = bump(z, 1636. + 0.36 * (r - 39.), 29.) * bump(y, -54., 49.);
        let malar = bump(z, 1661., 18.) * bump(r, 44., 21.) * anterior;
        // Narrow the lower border ahead of the gonion. The survey sets
        // the breadth across the angles independently of this contour.
        let border = bump(z, 1595. + 0.36 * (r - 28.), 22.) * bump(r, 39., 20.) * plane;
        let jaw = 0.092 * angle + 0.091 * chin + 0.046 * border;
        // Let the brow taper into the vault. A narrow horizontal recess
        // casts a bar of shadow above both eyebrows on a smooth forehead.
        let brow =
            bump(z, 1699. + 2.3 * bump(r, 37., 15.), 13.8) * (0.46 + 0.54 * bump(r, 29., 30.));
        let bridge = bump(z, 1667., 25.) * bump(x, 0., 14.);
        let nose = bump(z, 1647., 15.) * bump(x, 0., 21.);
        let temple = bump(z, 1698., 47.) * side;
        let lips = bump(z, 1619., 8.2) * bump(x, 0., 17.);
        let throat = bump(z, 1589., 33.) * smooth(y, 39., -18.);
        // Move the eye and its margins together. The younger chart has
        // more vault above the orbit and a shorter lower face. Carry the
        // tissue under the cheek forward instead of only scaling the skull.
        let orbital = bump(z, 1688.3, 16.) * bump(r, 32.1, 26.) * smooth(y, -17., -52.);
        let pad = bump(z, 1629. + 0.23 * (r - 32.), 27.) * bump(r, 44., 18.) * smooth(y, -1., -54.);
        let fold = bump(r, 24. + 0.44 * (1641. - z), 6.6) * bump(z, 1631., 17.) * plane;
        let shelf = bump(z, 1658., 16.) * bump(r, 30., 15.) * anterior;
        let vault = bump(z, 1731., 48.);
        let width = 1.
            + fullness * (0.089 * cheek * side + 0.071 * angle + 0.115 * throat)
            + 0.044 * self.athletic * angle * side
            - f * (jaw + 0.028 * temple + 0.016 * vault + 0.022 * cheek)
            + j * (0.053 * vault + 0.025 * cheek
                - 0.045 * angle
                - 0.071 * chin
                - 0.012 * bump(z, 1659., 28.) * side);
        let narrow = (f * (2.45 * nose + 0.61 * bridge) + j * (2.6 * nose + 0.67 * bridge))
            * plane
            * smooth(r, 0., 12.);
        // Between the angle and the front of the masseter, the turn
        // onto the underside of the jaw is still quite broad. End the
        // change below the ear root, away from the measured angle.
        let border_fill = self.adult
            * (3.2 + 0.31 * f)
            * smooth(r, 27., 46.)
            * bump(z, 1607., 22.)
            * smooth(y, -66., -23.)
            * smooth(y, 10., -7.);
        let spread = x * width
            + x.signum() * border_fill
            + x.signum()
                * ((0.054 * f + 0.119 * j) * (r - 32.1) * orbital * smooth(r, 0., 14.) - narrow);
        let soft = fullness
            * (5.89 * cheek * bump(r, 44., 21.)
                + 1.26 * chin
                + 1.73 * malar
                + 9.81 * throat * bump(y, -51., 23.));
        // The cheekbone sits below the outer canthus. Change the sweep
        // into the cheek pad without moving the lid margin or the globe.
        let cheek_arc = bump(r, 43., 20.)
            * bump(z, 1656. + 0.31 * (r - 36.), 21.)
            * smooth(z, 1682., 1663.)
            * anterior;
        let hollow = self.orbital_hollow
            * bump(z, 1676. + 0.12 * (r - 32.), 5.8)
            * bump(r, 30., 16.)
            * smooth(z, 1682., 1677.)
            * plane;
        // In profile the lip descends from the base of the septum.
        // Carry the foot of the nose forward with its tip. The measured
        // projection of the tip from that foot is solved independently.
        let base = self.adult
            * (3.08 - 1.53 * f)
            * plane
            * smooth(z, 1621., 1635.)
            * smooth(z, 1686., 1653.)
            * smooth(r, 29., 5.);
        let front = plane
            * (f * (4.4 * brow + 3.18 * bridge + 2.17 * nose + 4.59 * chin
                - 1.54 * bump(z, 1736., 29.)
                - 1.26 * lips)
                + j * (4.14 * bridge + 1.7 * nose + 5.4 * brow + 6.72 * chin - 4.52 * vault
                    + 1.8 * lips))
            + self.adult * (3.8 - 4.6 * f) * cheek_arc
            + self.adult
                * (1.9 + 1.55 * f)
                * bump(r, 29., 15.)
                * bump(z, 1663. + 0.21 * (r - 29.), 14.)
                * smooth(z, 1681., 1666.)
                * plane
            + 1.45 * hollow
            - f * (3.65 * pad + 1.24 * fold)
            - j * (0.54 * malar + 7.86 * pad + 2.03 * fold - 2.41 * shelf)
            - base
            - self.adult * (1.14 - 1.07 * f) * plane * bump(z, 1619., 14.) * bump(r, 0., 24.)
            - soft;
        let lift = f
            * (1.65 * nose * plane
                + 5.32 * chin
                + 2.43 * angle * side
                + 1.6 * bump(z, 1688., 16.) * bump(r, 44., 11.) * plane)
            + h * j
                * (8.14 * chin + 3.21 * angle * side
                    - 13.15 * bump(z, 1689., 49.) * smooth(y, 47., -37.))
            + h * (0.06 * f + 0.155 * j) * (z - 1688.3) * orbital;
        // A Gaussian offset still moves the highest ring at 1800 mm.
        // End facial height changes on the vault, preserving the crown
        // which anchors the requested stature at every age.
        let vertical = (lift - 4.26 * fullness * angle * side) * smooth(z, 1798., 1744.);
        let face = [
            h * spread,
            h * (y + front),
            1800. - (1800. - z) * h + vertical,
        ];
        // Join in the direction of the jaw. The anterior chin is not
        // part of the neck circumference, even on a heavy build.
        let under = smooth(authored[1], 3., -72.);
        mix(neck, face, smooth(authored[2], 1567., 1620. - 31. * under))
    }

    fn trunk_detail(&self, [x, y, z]: Point, tone: f64) -> [f64; 2] {
        let r = x.abs();
        let f = self.female;
        let ant = smooth(y, 0., -92.);
        let post = smooth(y, 0., 91.);
        let lateral = smooth(r, 87., 162.);
        let scapula = bump(r, 92. + 0.17 * (z - 1360.), 43.) * bump(z, 1401. - 0.22 * r, 64.);
        let spine = bump(r, 0., 15.) * bump(z, 1232., 280.);
        let lumbar = bump(r, 39., 25.) * bump(z, 1170., 166.);
        let flank = bump(z, 1283. + 0.31 * (y - 31.), 128.) * lateral;
        let groin = bump(z, 914. + 0.61 * r, 13.) * bump(r, 93., 63.);
        let oblique = bump(r, 82. + 0.21 * (z - 1100.), 31.) * bump(z, 1157., 107.);
        // The Sculta trunk already carries a central groove and the
        // transverse breaks in the two columns. Return some of the
        // midline to the surface before varying the relief with tone.
        let bridge = self.adult
            * ((0.95 + 0.49 * f) * bump(r, 0., 9.) * bump(z, 1175., 151.)
                - 1.45 * f * bump(r, 38., 32.) * bump(z, 1174., 147.));
        let raphe = bump(r, 0., 19.) * bump(z, 1210., 99.);
        let mut rectus = bump(r, 38., 34.) * bump(z, 1169., 149.);
        for h in [1112., 1172., 1230.] {
            rectus *= 1. - 0.31 * bump(z, h - 0.0027 * x * x + 0.054 * x, 13.);
        }
        let navel = bump(z, 1110., 7.3) * bump(r, 0., 8.);
        let xy = bridge
            + tone
                * ((1. - 0.6 * f) * (4.53 * rectus + 3.23 * oblique)
                    - (0.85 - 0.46 * f) * raphe
                    - 3.57 * groin)
            // The notch of the throat is drawn with the collarbones, at the height of suprasternale.
            - self.adult * 7.7 * navel;
        [
            x.signum() * tone * ((13. - 5. * f) * flank - 3.88 * lateral * bump(z, 1084., 59.)),
            -xy * ant + post * tone * (7.54 * scapula + 5.6 * lumbar - 7.74 * spine),
        ]
    }

    /// The seat is round below its peak and ends in a fold, under which the thigh sets back.
    fn gluteal(&self, [x, y, z]: Point) -> f64 {
        let r = x.abs();
        let rear = smooth(y, 5., 60.);
        // The fold rises and fades towards the outside of the thigh.
        let v = z - 818. - 0.0022 * (r - 60.).max(0.).powi(2);
        let across = smooth(r, 8., 40.) * smooth(r, 150., 95.);
        let round = 9. * smooth(v, -4., 26.) * smooth(v, 96., 34.);
        let under = 11. * smooth(v, 7., -9.) * smooth(v, -150., -20.);
        self.adult * (1. - 0.4 * self.stocky) * rear * across * (round - under)
    }

    fn leg_detail(&self, [x, y, z]: Point, tone: f64) -> [f64; 2] {
        let u = x.abs() - 96.;
        let front = smooth(y, -4., -52.);
        let rear = smooth(y, 0., 56.);
        let side = smooth(u.abs(), 9., 47.);
        // Oblique heads of gastrocnemius below the popliteal space.
        let medial = bump(u, -21., 20.) * bump(z, 308. + 0.48 * u, 69.);
        let lateral = bump(u, 25., 21.) * bump(z, 348. + 0.41 * u, 63.);
        let achilles = bump(u, 0., 10.) * bump(z, 191., 68.);
        let tibia = bump(u, -5. + 0.082 * (z - 391.), 11.8) * bump(z, 331., 126.);
        let medial_quad = bump(u, -33., 22.) * bump(z, 550. - 0.39 * u, 39.);
        let lateral_quad = bump(u, 42., 39.) * bump(z, 684. - 0.31 * u, 97.);
        let quad = bump(u, 8. - 0.094 * (z - 673.), 32.) * bump(z, 676., 82.);
        let leg_front =
            (5.6 * tibia + 8.35 * medial_quad + 6.63 * lateral_quad + 6.84 * quad) * front;
        let leg_back = (8.8 * medial + 6.3 * lateral + 4.5 * achilles
            - 4.72 * bump(z, 492. + u * 0.19, 25.) * bump(u, 0., 31.))
            * rear;
        let line = side
            * (bump(z, 495. - u * 0.12, 26.) * 3.43
                + 5.3 * lateral_quad
                + 4.7 * medial_quad
                + 3.9 * (medial + lateral));
        // The surface over the patella widens towards its upper border.
        // Preserve the two hollows beside the tendon even at low muscle
        // tone. Only the displacement of the adjacent bellies scales with it.
        let v = z - 501. + 0.09 * u;
        let radius = 15.8 + 8.1 * smooth(v, -23., 9.);
        let margin = (u + 0.08 * v).abs();
        let plate = 1. - smooth((margin / radius).hypot(v / 28.), 0.56, 1.34);
        let tendon = bump(u, 0.09 * v, 12.) * bump(v, -37., 28.);
        let sulcus = bump(margin, 21. + 0.085 * v, 9.) * bump(v, -24., 24.);
        let tibial_head = bump(u, -3., 14.) * bump(v, -62., 14.);
        let suprapatellar = bump(u, 3., 22.) * bump(v, 42., 24.);
        let joint_line = bump(v, -18. - 0.17 * u, 7.7) * side;
        let condyle = bump(v, 5. - 0.21 * u, 19.) * side;
        let fibular_head = bump(u, 43., 13.) * bump(v, -42., 13.);
        let relief = self.adult * (0.51 + 0.38 * tone - 0.19 * self.stocky);
        let knee = front
            * (9.6 * plate + 4.6 * tendon + 3.8 * tibial_head + 2.7 * suprapatellar
                - 3.8 * sulcus
                - 1.57 * joint_line);
        let sidewall = 3.6 * condyle - 1.83 * joint_line + 4.31 * fibular_head;
        let mut width = u.signum() * (tone * line + relief * sidewall);
        let mut depth = tone * (leg_back - leg_front) - relief * knee;
        if self.adult > 0. && (139. ..445.).contains(&z) {
            // The lower medial belly and higher lateral belly meet the
            // two shoulders of the tendon above the ankle.
            let calf = self.adult
                * (1. - 0.39 * self.stocky)
                * smooth(z, 139., 211.)
                * smooth(z, 445., 391.);
            let inside = smooth(u, 3., -32.);
            let outside = smooth(u, 3., 37.);
            let soleus = bump(z, 232., 75.) * smooth(y, -28., 15.);
            // A ridge is present in the Sculta sheet. Fill the broad
            // lateral plane without carving another groove beside it.
            let tibialis = bump(u, 13. + 0.057 * (z - 300.), 23.) * bump(z, 299., 109.);
            let ridge = 1.56 * tibialis - 2.1 * tone * tibia;
            width += calf
                * (outside * (2.55 * bump(z, 324., 62.) + 3.16 * soleus)
                    - inside * (3.73 * bump(z, 288., 60.) + 2.43 * soleus));
            // Carry the lower contour through the turn above the tendon.
            // The steepest change on the unmodified sheet is near 310 mm.
            let lower = 1.26 * bump(z, 261., 43.) - 1.05 * bump(z, 312., 23.);
            let back = 2.42 * medial + 1.76 * lateral - 2.42 * bump(z, 337., 69.) + lower;
            depth += calf * (back * rear - front * ridge);
        }
        [x.signum() * width, depth]
    }

    /// Lateral displacement in rest mm and width/depth redistribution
    /// around the shaft. The thumb faces forward in the standing pose.
    fn forearm(&self, across: f64, y: f64, z: f64) -> [f64; 3] {
        if self.adult == 0. || !(905. ..1268.).contains(&z) {
            return [0., 1., 1.];
        }
        let roll = self.adult
            * (1. - 0.32 * self.stocky)
            * smooth(z, 905., 953.)
            * smooth(z, 1268., 1183.);
        let oval = 1. + roll * (0.128 * bump(z, 986., 114.) + 0.058 * bump(z, 1180., 71.));
        let sweep = roll
            * bump(z, 1083., 87.)
            * (3.1 * bump(y, -18., 23.) * smooth(across, -5., 21.)
                - 1.67 * bump(y, 19., 18.) * smooth(across, 0., -18.));
        // Keep thickness over the distal tendons as the two sides flatten.
        let wrist = 0.042 * roll * bump(z, 946., 54.);
        [sweep, oval, (1. + wrist) / oval]
    }

    fn arm_detail(&self, [x, y, z]: Point, tone: f64, line: f64) -> [f64; 2] {
        let u = x.abs() - line;
        let outer = smooth(u, 3., 38.);
        let front = smooth(y, -2., -35.);
        let back = smooth(y, 10., 44.);
        let cap = bump(z, 1396. + 0.38 * u, 77.);
        let elbow = bump(z, 1188., 17.);
        let brachial = bump(z, 1286. - 0.14 * u, 64.);
        let forearm = bump(u, 18. - 0.24 * (1102. - z), 24.) * bump(z, 1094., 79.);
        [
            x.signum() * tone * outer * (17.45 * cap + 4.07 * elbow + 5.61 * forearm),
            tone * (back * (5.78 * elbow + 8.14 * brachial + 7.4 * cap)
                - front * (10.1 * brachial - 2.33 * elbow + 7.3 * cap + 4.55 * forearm)),
        ]
    }

    pub(crate) fn map(&self, region: Region, p: Point) -> Point {
        let authored = p.map(|a| a * 1000.);
        let mut p = authored;
        if matches!(region, Region::Head | Region::Body) {
            let d = self.face.shift(authored);
            (0..3).for_each(|i| p[i] += d[i]);
        }
        let section = self.form.at(region, p, self.adult);
        let [x, y, z] = section.point_mm;
        let coverage = section.weight;
        let w = self.build;
        let s = self.transverse;
        let j = self.juvenile;
        let f = self.female;
        let h = self.head;
        let chest = bump(z, 1334., 140.);
        let waist = bump(z, 1131., 127.);
        let hip = bump(z, 913., 137.);
        let shoulder = smooth(z, 1290., 1460.) * smooth(z, 1550., 1480.);
        let neck = smooth(z, 1470., 1545.);
        let shoulder_width =
            1. + 0.117 * w.shoulders - 0.096 * f - 0.041 * j + 0.048 * self.athletic;
        let pelvis_width = 1. + 0.098 * w.hips + 0.036 * f * (1. - coverage);
        let neck_width = h
            * self.girth.along_neck(z)
            * (1. + 0.148 * w.neck - 0.145 * f - 0.16 * j + 0.038 * self.stocky
                - 0.03 * self.slender);
        let tone = self.adult
            * (0.40 + 0.41 * self.athletic - 0.32 * self.stocky + 0.27 * self.slender)
                .clamp(0.16, 1.);
        let waist_width = 0.162 * w.waist - 0.006 * f
            + 0.068 * j
            + lerp(0.10, 0.112, self.adult) * self.adipose
            - self.adult * (0.043 + 0.064 * self.athletic + 0.031 * f) * (1. - 0.71 * self.stocky);
        let chest_width = 0.116 * w.chest + 0.044 * self.athletic - 0.059 * f * (1. - coverage)
            + (self.girth.chest - 1.);
        // The acromion does not shrink in proportion to an underfilled
        // abdomen. Leave clearance for the adducted arm on a broader trunk.
        let g = self.developed;
        let shoulder_location = 187. * (shoulder_width + 0.52 * (s - 1.))
            + 25. * self.slender
            + 32. * self.stocky
            + 8.4 * g;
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
        // Shoulders slope down from the neck. The tip of the shoulder lies as high as the
        // notch of the breastbone, 82 percent of stature in ANSUR II.
        let slope = SHOULDER_DROP * self.adult;
        let z_body = z_body
            - slope
                * smooth(x.abs(), 55., 205.)
                * smooth(z, 1180., 1440.)
                * smooth(z, 1590., 1540.);
        let bulk = lerp(s, 1. + (s - 1.) * 0.31, neck);
        let base = 1. + 0.09 * j;
        // Keep the standing adjustment small. The change to the aspect
        // ratio is about twice the fractional change to either radius.
        let upright = coverage * (0.024 + 0.012 * f) * bump(z, 1134., 157.)
            + self.adult * (0.009 + 0.005 * f) * bump(z, 978., 106.);
        let trochanter = (0.013 * self.adult + 0.044 * self.slender - 0.055 * tone * (1. - f))
            * bump(z, 892., 129.);
        let lateral_bulk = bulk
            + (s - 1.)
                * (0.34 * section.response
                    - self.stocky * 0.36 * smooth(z, 800., 960.) * smooth(z, 1450., 1230.));
        let sagittal_bulk = bulk + (s - 1.) * section.response;
        let breadth =
            (base + chest_width * chest + waist_width * waist + (pelvis_width - 1.) * hip
                - upright
                + trochanter)
                * (1. + (shoulder_width - 1.) * shoulder);
        let depth = base
            + waist_width * waist
            + chest_width * chest
            + self.adipose * lerp(0.066 * waist, 0.041 * bump(z, 1160., 184.), self.adult)
            + upright
            + (0.096 * w.hips - 0.008 * f) * hip;
        let front = smooth(y, -4., -80.);
        let belly = -(10. * self.adipose + 13. * j + 4. * self.senior)
            * lerp(waist, bump(z, 1114., 161.), self.adult)
            * front;
        // A drop: long gentle slopes above and beside, a full lower half and a fold beneath
        // it. The sternum stays flat between the two.
        let radius = x.abs();
        // The Sculta trunk has a pectoral margin cut into it. Carry the
        // volume over that line without stacking the crease through the pad.
        let line = 1309. + 0.0016 * (radius - 72.).powi(2);
        let blend = smooth(z, line - 54., line + 60.) - smooth(z, line - 10., line + 18.);
        // The crease cut along that line is filled in everyone. Only a grown woman's pad holds
        // it; elsewhere it printed a level groove under the chest muscle of men and children.
        let crease = 3. * bump(z, line, 7.) * bump(radius, 77., 62.) * smooth(y, 0., -102.);
        let margin =
            13. * bump(radius, 76., 75.) * bump(z, 1360., 77.) * blend * smooth(y, 0., -102.)
                + crease;
        let centre = 88. + 0.12 * (z - 1290.);
        let rise = z - (1290. - 8. * self.adipose - 0.10 * (radius - centre));
        let reach = lerp(57. + 6. * self.adipose, 130., smooth(rise, -17., 25.));
        let width = 81. + 11. * smooth(radius - centre, -14., 29.);
        let across = (radius - centre) / width;
        let near = (1. - across.powi(2) - (rise / reach).powi(2)).max(0.);
        let pad = ((54. + 13. * self.adipose) * near.powf(1.32)
            + 4. * bump(z, 1293., 31.) * bump(radius, 80., 61.)
            + 4. * bump(z, 1344., 71.) * bump(radius, 110., 60.))
            * front
            + margin;
        let legacy = 22. * bump(z, 1312., 66.) * bump(radius, 80., 64.) * smooth(y, -14., -90.);
        let thorax = -f * lerp(legacy, pad, self.adult) - (1. - f * self.adult) * crease;
        // Hand the generic projection over to the more specific pectoral
        // field. Stacking the two produces a shelf below the clavicle.
        let upper = coverage
            * (1. - f)
            * (1. - g)
            * (7. + 8. * self.athletic)
            * bump(z, 1357., 62.)
            * bump(x.abs(), 83., 63.)
            * front;
        let seat = self.adult
            * bump(z, 854., 123.)
            * smooth(y, 12., 87.)
            * ((6. + 6. * f) * bump(x.abs(), 92., 59.)
                + 9. * f * bump(z, 945., 103.) * bump(x.abs(), 84., 75.)
                - 6. * bump(x, 0., 20.)
                - 9. * bump(x, 0., 9.) * smooth(z, 835., 865.) * smooth(z, 985., 925.))
            + self.gluteal([x, y, z])
            // Spread the posterior peak up the ilium. The extra projection
            // on the lateral half of the seat fades before the gluteal fold.
            + self.adult * f * smooth(y, 26., 90.)
                * (6.5 * bump(z, 981., 51.) * bump(radius, 76., 88.)
                    - 13.2 * bump(z, 895., 72.) * bump(radius, 78., 75.));
        // Leave space for the humerus below the glenoid, including a
        // fitted arm in adduction. Keep the clavicle and shoulder independent.
        let axilla = (22. + 14. * j - (18. - 7. * self.stocky) * coverage
            + 8.5 * g * bump(y, 4., 87.))
            * smooth(z, 1020., 1250.)
            * smooth(z, 1470., 1338.)
            * smooth(x.abs(), 0., 180.);
        let trunk = self.trunk_detail([x, y, z], tone);
        let relief = if g > 0. && (820.0..1610.).contains(&z) {
            crate::physique::trunk([x, y, z], f).map(|v| v * g)
        } else {
            [0.; 3]
        };
        let torso = [
            (x + trunk[0] + relief[0]) * lateral_bulk * lerp(breadth, neck_width, neck)
                - x.signum() * axilla,
            (y * lerp(depth, neck_width, neck) + belly + thorax - upper
                + seat
                + trunk[1]
                + relief[1])
                * sagittal_bulk,
            z_body + relief[2],
        ];
        let out = match region {
            Region::Head => self.cranial([x, y, z], torso, authored),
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
                    + 0.08 * j
                    + self.adult * (0.052 - 0.032 * f) * bump(z, 704., 110.)
                    - (0.105 * self.adult + 0.021 * tone) * bump(z, 477., 94.);
                // Keep femoral heads inside their sockets and preserve a gap
                // between medial surfaces even when diameter increases.
                let center = (91. + 10. * smooth(z, 940., 76.)) * x.signum();
                let local = local * self.girth.along_leg(z);
                let breadth = (1. + (s - 1.) * 0.72) * local * (1. - 0.06 * f * upper);
                let center_scale = lerp(
                    breadth,
                    1. + (s - 1.) * 0.55 + 0.04 * f,
                    smooth(z, 780., 430.),
                );
                let hip_flare = self.adult
                    * (0.014 + 0.03 * f + 0.023 * self.stocky)
                    * bump(z, 820., 105.)
                    * smooth(x.abs(), 87., 159.);
                let delta = self.leg_detail([x, y, z], tone);
                let [lx, ly] = if g > 0. && (155.0..900.).contains(&z) {
                    crate::physique::leg([x, y, z]).map(|v| v * g)
                } else {
                    [0.; 2]
                };
                // A change in thigh girth must not translate the entire
                // femur laterally. Ease its outer contour into the hip.
                let sweep = self.adult * (1. - 0.71 * f) * bump(z, 722., 91.);
                // The mass solve already narrows the limbs as trunk relief
                // grows. Let the thigh expand on both sides of the shaft.
                let outside = 20.8 * smooth(radius, 106., 175.);
                let inside = (6.5 + 8. * g) * smooth(radius, 3., 22.) * smooth(radius, 85., 41.);
                let thigh = x.signum() * sweep * (outside + inside);
                let vx = (center * center_scale + (x + delta[0] + lx - thigh - center) * breadth)
                    * (1. + hip_flare);
                let vy = (y + delta[1] + ly)
                    * lerp(
                        (s + (s - 1.) * section.response) * local,
                        1. + 0.056 * j + 0.08 * (s - 1.) - 0.034 * f,
                        foot,
                    );
                let saddle = lerp(smooth(z, 782., 909.), smooth(z, 725., 916.), self.adult);
                mix([vx, vy + seat * bulk, leg_z], torso, saddle)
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
                    (1. + (s - 1.) * 0.75)
                        * (1. + 0.106 * self.athletic - 0.068 * f
                            + 0.056 * j
                            + self.adult * (0.086 + 0.16 * self.stocky) * bump(z, 1290., 125.)
                            + tone * (0.142 - 0.049 * f) * bump(z, 1351., 107.)),
                    (1. - 0.056 * f + 0.088 * j + 0.125 * g) * (1. + (s - 1.) * 0.24),
                    hand,
                );
                let slim = self.girth.along_arm(z);
                let width = width * slim;
                // Keep the inner surface of a slimmer arm beside the ribs.
                let center = shoulder_location + (line - 187.) * len - 52. * (1. - self.girth.arm);
                let delta = self.arm_detail([x, y, z], tone, line);
                let [ax, ay, az] = if g > 0. && z > 925. {
                    crate::physique::arm([x, y, z], line).map(|v| v * g * smooth(z, 925., 960.))
                } else {
                    [0.; 3]
                };
                let across = x + delta[0] + ax - x.signum() * line;
                let cap = self.girth.deltoid(across * x.signum(), z);
                let [sweep, oval, depth] = self.forearm(across * x.signum(), y, z);
                let cx = x.signum() * (center + sweep) + across * width * cap * oval;
                let cy = lerp(-14., 9., smooth(z, 930., 1183.));
                let arm = [
                    cx,
                    cy + (y + delta[1] + ay - cy) * width * depth,
                    self.shoulder - slope + (z - 1470.) * len + az,
                ];
                let shoulder_mix = lerp(
                    smooth(z, 1325., 1488.) * smooth(x.abs(), 239., 135.),
                    smooth(z, 1300., 1470.) * smooth(x.abs(), 207., 115.),
                    self.adult,
                );
                let mut out = mix(arm, torso, shoulder_mix);
                out[0] += 17. * x.signum() * (1. - self.adult * shoulder_mix);
                out
            }
        };
        let mut out = out;
        // The shoulders of an adult hang lower than the form was authored, and the armpit went down
        // with them until a level cut at the chest ran through the arms. Lift its arch again.
        if matches!(region, Region::Body | Region::Arm) {
            let [ax, ay, az] = authored;
            let arch = smooth(ax.abs(), 104., 175.)
                * smooth(ax.abs(), 265., 202.)
                * smooth(az, 1210., 1343.)
                * smooth(az, 1460., 1343.)
                * bump(ay, 5., 64.);
            out[2] += self.adult * 0.45 * SHOULDER_DROP * arch;
        }
        if matches!(region, Region::Body | Region::Leg) {
            let level = smooth(z, 700., 890.) * smooth(z, 1040., 930.);
            let crest =
                0.5 * (smooth(z, 640., 800.) + smooth(z, 830., 950.)) * smooth(z, 1180., 960.);
            let side = smooth(radius, 60., 165.);
            out[0] *=
                1. + side * (self.girth.hips * crest + self.girth.waist * bump(z, 1135., 165.));
            out[1] *= 1. + self.girth.corner * level * bump(radius, 145., 50.);
            // An oval narrows at the flank and gains front-to-back depth.
            // Preserve its area before the final whole-body mass solve.
            let flank = self.adult * f * (1. - 0.72 * self.stocky);
            let oval = 1. - flank * 0.046 * bump(z, 1114., 97.);
            out[0] *= oval;
            out[1] /= oval;
        }
        out.map(|a| a * (self.height / 1800.))
    }

    // The reference skeleton needs only girth, with no second fit.
    pub(crate) fn fit(&mut self, b: &Basis, target: f64) -> Result<Vec<Point>> {
        self.fit_surface(b, target, |_, _| Ok(Vec::new()))
    }

    /// All transverse changes are affine in the unknown scale. With fixed
    /// vertical coordinates, signed volume is a quadratic in that scale.
    /// Form the coefficients at three independent scale settings and solve
    /// the bracketed scalar equation without remeshing for each iteration.
    pub(crate) fn fit_surface(
        &mut self,
        b: &Basis,
        target: f64,
        support: impl FnOnce(Self, &[Point]) -> Result<Vec<(usize, Point)>>,
    ) -> Result<Vec<Point>> {
        let generate = |s: f64| {
            let shape = Self {
                transverse: s,
                ..*self
            };
            let mut points = b
                .points
                .iter()
                .zip(&b.regions)
                .map(|(&p, &r)| shape.map(r, p))
                .collect::<Vec<_>>();
            b.junctions.apply(&mut points, self.adult);
            points
        };
        let scale_min = 0.69;
        let scale_max = 1.55;
        let mut lo = generate(scale_min);
        let mut hi = generate(scale_max);
        self.junction_relief(b, &mut lo, &mut hi, scale_min, scale_max);
        let unit = self.height / 1800.;
        let heights = [self.lean, self.adult * (1. - self.female)].map(|g| g * unit);
        crate::landmarks::apply(b, &mut lo, &mut hi, [scale_min, scale_max], heights);
        // First fit the joined surface to locate the arm bones. A common
        // displacement on both endpoints keeps the height independent
        // of scale. Solve again to return displaced volume to the same
        // budget as the rest of the flesh.
        let solve = |lo: &[Point], hi: &[Point]| -> Result<(f64, Vec<Point>)> {
            let at = |t| {
                lo.iter()
                    .zip(hi)
                    .map(|(&a, &b)| mix(a, b, t))
                    .collect::<Vec<_>>()
            };
            let a = volume(lo, &b.faces);
            let c = volume(hi, &b.faces);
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
            Ok((lerp(scale_min, scale_max, t), at(t)))
        };
        let (s, trial) = solve(&lo, &hi)?;
        self.transverse = s;
        let changes = support(*self, &trial)?;
        if changes.is_empty() {
            return Ok(trial);
        }
        for (i, delta) in changes {
            lo[i] = add(lo[i], delta);
            hi[i] = add(hi[i], delta);
        }
        let (s, points) = solve(&lo, &hi)?;
        self.transverse = s;
        Ok(points)
    }

    // Sample the joined surface once at the authored transverse scale.
    // Both endpoints then receive the same material displacement field,
    // with only transverse displacements scaled by the radius. Scaling
    // the vertical component too would add a cubic term to the volume.
    fn junction_relief(&self, b: &Basis, lo: &mut [Point], hi: &mut [Point], low: f64, high: f64) {
        let gain = self.developed;
        if gain == 0. {
            return;
        }
        let unit = self.height / 1800.;
        let reference = Self {
            transverse: 1.,
            ..*self
        };
        let axis = |i: usize| {
            reference
                .map(Region::Arm, b.joints[i].head_m)
                .map(|v| v / unit)
        };
        let shoulder = crate::junction::Axis::through(axis(50), axis(52));
        for ((p, q), &kind) in lo.iter_mut().zip(hi).zip(&b.regions) {
            if !matches!(kind, Region::Arm | Region::Body | Region::Leg) {
                continue;
            }
            let at = mix(*p, *q, (1. - low) / (high - low)).map(|v| v / unit);
            let d = if at[2] > self.shoulder - 370. && at[2] < self.shoulder + 135. {
                shoulder.surface(at)
            } else if kind != Region::Arm && at[2] < self.hip + 198. && at[2] > self.hip - 308. {
                crate::junction::seat(at, self.hip)
            } else {
                continue;
            };
            for j in 0..3 {
                let shift = unit * gain * d[j];
                p[j] += shift * if j == 2 { 1. } else { low };
                q[j] += shift * if j == 2 { 1. } else { high };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Silhouette regression for the two studio subjects. These ratios are
    /// design checks between tapes, independent of the survey in girth.rs.
    #[test]
    fn the_forearm_and_calf_keep_their_width_between_tapes() {
        use crate::math::{cross, dot, unit};
        for who in ["26y woman 165cm 60kg", crate::EXAMPLE_ADULT] {
            let body = crate::Body::fit(&crate::parse(who).unwrap()).unwrap();
            let cut = |first: usize, t: f64| {
                let a = body.joints[first].head_m;
                let b = body.joints[first + 2].head_m;
                let plane = crate::Plane::new(mix(a, b, t), sub(a, b)).unwrap();
                let section = body.bind_section(&plane, true).unwrap();
                let mut rings = section.rings.iter().filter(|r| r.contains_origin);
                let ring = rings.next().unwrap();
                assert!(rings.next().is_none());
                let n = plane.normal;
                let across = unit(sub([1., 0., 0.], mul(n, n[0])));
                let span = |axis| {
                    let range = ring.path_m.iter().map(|&p| dot(p, axis));
                    range.clone().fold(f64::NEG_INFINITY, f64::max)
                        - range.fold(f64::INFINITY, f64::min)
                };
                (span(across), span(cross(n, across)))
            };
            for (arm, leg) in [(52, 4), (78, 24)] {
                for (start, fraction) in [(arm, 0.55), (leg, 0.60)] {
                    let (width, depth) = cut(start, fraction);
                    assert!(
                        (0.85..1.15).contains(&(width / depth)),
                        "{who} {start} {fraction} {width} by {depth}"
                    );
                }
                let [upper, lower, ankle] = [0.35, 0.60, 0.90].map(|t| cut(leg, t).0);
                assert!(upper > lower && lower > ankle, "{who} {leg}");
            }
        }
    }

    #[test]
    fn the_neutral_pupil_keeps_its_chart_position_including_depth() {
        let basis = Basis::get().unwrap();
        for who in [
            "26y woman 165cm 60kg",
            "28y man 178cm 78kg",
            "3y girl 95cm 14kg",
        ] {
            for face in [0, 7, 14, 37] {
                let mut request = crate::parse(who).unwrap();
                request.face = face;
                let shape = Shape::new(&request.resolve().unwrap(), 0.5, basis);
                for side in [1., -1.] {
                    // Evaluate the original central depth in the fitting chart,
                    // independently of the spherical transport in cranial().
                    let p = [32.1 * side, -67.5 - 12.04 - 1.14, 1688.3];
                    let desired = shape.planes(add(p, shape.face.shift(p)), [0.; 3], p);
                    let pole = [p[0], EYE_CENTRE[1] - GLOBE_RADIUS - CORNEAL_RISE, p[2]];
                    let actual = shape.map(Region::Head, mul(pole, 0.001));
                    assert!(
                        length(sub(actual, mul(desired, shape.height / 1800.))) < 1e-10,
                        "{who} {face} {side}: {actual:?}"
                    );
                }
            }
        }
    }
}
