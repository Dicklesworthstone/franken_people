//! Relief that crosses a stitched ring is defined on the relaxed surface.
//! Unsmoothed station coordinates on either side of a join have different
//! parameterizations. A single spatial field keeps the attachment continuous.
use crate::{
    Point,
    shape::{bump, smooth},
};

/// Local coordinates at the glenohumeral centre. The transverse coordinate
/// points laterally in the plane normal to the upper arm. The longitudinal
/// coordinate increases towards the elbow.
pub(crate) struct Axis {
    pivot: Point,
    cosine: f64,
    sine: f64,
}

impl Axis {
    pub(crate) fn through(shoulder: Point, elbow: Point) -> Self {
        let dx = elbow[0] - shoulder[0];
        let dz = shoulder[2] - elbow[2];
        let d = dx.hypot(dz);
        Self {
            pivot: shoulder,
            cosine: dz / d,
            sine: dx / d,
        }
    }
    pub(crate) fn surface(&self, [x, y, z]: Point) -> Point {
        let [a, b, c] = self.pivot;
        let r = x.abs();
        let (u, v) = (self.cosine, self.sine);
        let h = (r - a) * v - (z - c) * u;
        let w = (r - a) * u + (z - c) * v;
        let q = y - b;
        let outside = smooth(w, 0., 52.);
        let front = smooth(q, -6., -58.);
        let back = smooth(q, 5., 65.);
        let shoulder = smooth(r, a - 72., a + 8.);
        let upper = smooth(h, -75., -3.) * smooth(h, 333., 257.);
        let height = h + 0.22 * q;
        let cap = bump(height, 39., 82.);
        let break_line = 117. - 0.35 * q + 0.19 * w;
        let cleft = bump(h, break_line, 19.);
        let triceps = bump(h, 195. - 0.19 * q, 58.);
        let tendon = bump(h, 246., 49.);
        let shaft = bump(h, 150., 89.);
        let belly = bump(h, 176. - 0.18 * w, 62.) * bump(w, -7., 32.);
        let boundary = bump(w, 28. - 0.23 * (h - 170.), 14.) * shaft;
        let groove = bump(w, -28. + 0.21 * (h - 170.), 17.) * shaft;
        let long = bump(w, -17., 27.) * bump(h, 155., 69.);
        let side = bump(w, 38., 24.) * bump(h, 171., 60.);
        // Round the entire cap into the outer humeral surface. Applying
        // this displacement just to the outer edge leaves a vertical step
        // on the anterior and posterior surfaces of a thick shoulder.
        let arch = smooth(w, -31., 85.) * bump(height, 30., 106.);
        let lateral = upper
            * (outside * (10. * triceps - 2.6 * cleft - 13.5 * shaft - 2.75 * tendon) - 32. * arch);
        let forward = 5.6 * cap - 11.1 * shaft - 4.6 * cleft + 9. * belly
            - 5. * boundary
            - 4. * groove
            - 9. * tendon;
        let posterior = 3.4 * cap - 13.9 * shaft - 2.8 * cleft + 6. * long + 8. * side
            - 5. * bump(w, 16., 15.) * triceps;
        let across = (back * posterior - front * forward) * upper * shoulder;
        // The clavicular and sternal heads of pectoralis meet an anterior
        // deltoid on the front of the cap. The posterior portion returns
        // to the scapular spine. Both continue across the stitch.
        let annulus = bump(z, c - 64., 83.) * smooth(r, a - 130., a - 71.);
        let line = a - 53. + 0.33 * (z - c + 72.);
        let seam = bump(r, line, 18.) * bump(z, c - 49., 77.);
        let pad = bump(r, line + 42., 41.) * bump(z, c - 55., 64.);
        let notch = bump(r, a - 52., 30.) * bump(z, c + 5., 68.);
        let infra = bump(z, c - 96. + 0.52 * (r - a + 81.), 16.) * bump(r, a - 58., 53.);
        let cuff = bump(z, c - 51. + 0.35 * (r - a + 88.), 32.) * bump(r, a - 55., 63.);
        let attach = front * (7. * seam - 7. * pad) + back * (6. * cuff - 3.5 * infra);
        let dz = -7. * notch + 0.0486 * bump(r, a + 13., 47.) * bump(z, c + 21., 47.);
        let weight = smooth(h, 352., 270.) * smooth(z, c + 136., c + 71.);
        [
            x.signum() * lateral * u * weight,
            (across + attach * annulus) * weight,
            (dz + lateral * v) * weight,
        ]
    }
}

/// Lower gluteal fold curves around the thigh and fades before the lateral
/// ridge. A central cleft continues up to the two posterior pelvic dimples.
pub(crate) fn seat([x, y, z]: Point, hip: f64) -> Point {
    let r = x.abs();
    let side = smooth(r, 95., 158.);
    let rear = smooth(y, 20., 92.);
    let front = smooth(y, -6., -73.);
    let t = z - hip + 940.;
    // The trunk loft is already fullest high on the pelvis. Carry its
    // volume down across the join, ending at the lower gluteal fold.
    let pad = bump(r, 85., 63.) * bump(t, 837. - 0.24 * (r - 85.), 52.);
    let high = bump(r, 67., 59.) * bump(t, 905., 36.);
    let crease = bump(t, 795. + 0.33 * (r - 83.), 20.) * bump(r, 75., 53.);
    let seam = bump(r, 0., 16.) * bump(t, 885., 57.);
    let dimple = bump(r, 48., 15.) * bump(t, 949. - 0.16 * r, 18.);
    let ridge = bump(t, 986. - 0.36 * (r - 102.), 32.) * bump(r, 116., 41.);
    let notch = bump(t, 963. + 0.68 * r, 16.) * bump(r, 81., 53.);
    let trochanter = bump(t, 893., 88.);
    let cheek = bump(r, 133., 31.) * bump(t, 733., 97.);
    let raphe = bump(r, 86. + 0.47 * (t - 742.), 17.) * bump(t, 715., 71.);
    let dx = side * (5.14 * trochanter - 6. * bump(t, 772., 57.));
    let dy = rear * (16. * pad - 4. * high - 4.5 * crease - 15. * seam - 4.5 * dimple + 5. * ridge)
        + front * (6. * notch - 6. * cheek + 5. * raphe);
    let fade = smooth(t, 632., 710.) * smooth(t, 1138., 1050.);
    [fade * x.signum() * dx, fade * dy, 0.]
}
