//! Regional anatomy on the axial Sculta stations. All lengths in this
//! file are millimetres in the unit-height construction, before fitting.
//! Displacements depend on the rest section only, so the volume solve
//! remains quadratic and the same field applies to the joint axes.
use crate::{
    Point,
    shape::{bump, smooth},
};

/// A rounded plateau with a shorter transition than a Gaussian.
fn round(x: f64, r: f64) -> f64 {
    let q = x / r;
    (-(q * q).powi(2)).exp()
}

fn chest(r: f64, z: f64) -> f64 {
    // The lower attachment curves up towards the axillary fold. The medial
    // border follows the sternum, the upper fibres fan out to the clavicle.
    let h = z - (1290. + 0.006 * (r - 74.).powi(2) + 9. * smooth(r, 118., 162.));
    let medial = smooth(r, 0., 18. + 12. * smooth(z, 1340., 1450.));
    let edge = r - (146. + 0.23 * (z - 1320.));
    let pad = smooth(h, -12., 38.)
        * smooth(edge, 33., -16.)
        * smooth(z, 1498. - 0.08 * r, 1410.)
        * medial;
    let volume = 0.55 + 0.45 * bump(r, 70., 79.) * bump(h, 63., 63.);
    let fold = bump(h, -4., 11.) * bump(r, 86., 68.);
    let groove = bump(r, 0., 11.) * bump(z, 1370., 72.);
    let border = bump(edge, 1., 17.) * bump(z, 1379., 61.);
    let clavicle = 1455. + 0.17 * r - 5.8 * bump(r, 52., 36.);
    let ridge = bump(z, clavicle, 9.) * bump(r, 90., 74.);
    let hollow = bump(z, clavicle + 13., 15.) * bump(r, 88., 53.);
    let outer = bump(r, 138., 45.) * bump(h, 46., 52.);
    let fan = bump(h, 84. - 0.34 * (r - 92.), 33.) * bump(r, 114., 77.);
    // Broad oblique volume behind the lower border. Continue a little
    // of that volume onto the ribs, underneath the narrow fold.
    let plate = bump(z, 1374. + 0.18 * (r - 76.), 80.) * bump(r, 71., 94.);
    let base = bump(z, 1288., 31.) * bump(r, 94., 75.);
    14. * pad * volume + 11.5 * outer - 3. * fold - 4. * groove - 5. * border
        + 4.4 * ridge
        + 11.5 * plate
        + 2. * base
        - 4.8 * hollow
        + 5.5 * fan
}

fn abdomen(x: f64, z: f64) -> f64 {
    let r = x.abs();
    let slope = 0.0028 * (r - 18.).powi(2) + 0.049 * x;
    let col = 39.5 + 0.067 * (z - 1155.);
    let inner = smooth(r, 0., 17.);
    let b = bump(r, col, 46.) * (0.78 + 0.22 * inner);
    let bands = [
        (1260., 35., 10.5),
        (1206., 39., 16.),
        (1139., 38., 11.5),
        (1058., 84., 9.16),
    ];
    let mut blocks = 0.;
    for (base, width, depth) in bands {
        let offset = z - base + slope;
        blocks += depth * b * (0.63 * bump(offset, 0., width) + 0.37 * round(offset, width * 0.81));
    }
    let raphe = bump(x, 0., 8.7) * bump(z, 1196., 164.);
    let arch = bump(z, 1271. - 0.52 * r, 17.) * bump(r, 92., 42.);
    let side = bump(r, 70. + 0.12 * (z - 1160.), 12.) * bump(z, 1160., 140.);
    let flange = bump(r, 110. + 0.21 * (z - 1132.), 32.) * bump(z, 1122., 85.);
    let hip = bump(z, 938. + 0.69 * r, 14.) * bump(r, 92., 57.);
    let iliac = bump(z, 968. + 0.69 * r, 22.) * bump(r, 96., 54.);
    let saw = (0..3)
        .map(|i| {
            let t = f64::from(i);
            bump(r, 135. - 12. * t, 27.) * bump(z, 1247. - 30. * t + 0.60 * (r - 115.), 13.)
        })
        .sum::<f64>();
    let line = bump(z, 1171. - 0.0011 * r * r + 0.059 * x, 7.2) * bump(r, 42., 43.);
    let fascia = bump(r, 19., 68.) * bump(z, 1204., 112.);
    blocks - raphe - 3.4 * side + 4.2 * arch + 10. * flange - 5.1 * hip + 3.4 * iliac + 4.5 * saw
        - 4. * line
        - 4.5 * fascia
}

fn back(r: f64, z: f64) -> f64 {
    let lat = bump(r, 112. + 0.45 * (z - 1270.), 50.) * bump(z, 1238., 99.);
    let teres = bump(z, 1329. + 0.44 * (r - 117.), 26.) * bump(r, 126., 43.);
    let scapula = bump(r, 103., 44.) * bump(z, 1402. + 0.19 * (r - 92.), 39.);
    let trap = bump(r, 30. + 0.19 * (z - 1300.), 36.) * bump(z, 1393., 103.);
    let lateral = bump(r, 41. + 0.18 * (z - 1182.), 21.) * bump(z, 1220., 109.);
    let groove = bump(r, 0., 13.) * bump(z, 1292., 249.);
    let line = bump(z, 1376. - 0.69 * (r - 61.), 15.) * bump(r, 86., 33.);
    25. * lat + 7. * teres + 9. * scapula + 7.25 * trap + 8. * lateral - 7. * groove - 3.2 * line
}

/// Return the lateral, posterior and superior components. Fade all
/// shoulder relief into the cervical section ahead of the mandible.
pub(crate) fn trunk([x, y, z]: Point, female: f64) -> Point {
    let r = x.abs();
    let side = smooth(r, 67., 145.);
    let front = smooth(y, 0., -82.);
    let rear = smooth(y, 4., 82.);
    let wing = bump(z, 1228. + 0.29 * y, 149.) * side;
    let waist = bump(z, 1081., 135.);
    let pelvis = bump(z, 940.6, 101.);
    let back_width = 0.7 + 0.3 * smooth(y, -30., 54.);
    // The posterior neck carries the breadth up to the mastoid. Anteriorly
    // the same field must end below the mandible, before the section turns
    // abruptly from the throat out toward the chin.
    let throat = smooth(y, -12., -52.);
    let below_jaw = smooth(z, 1601. - 31. * throat, 1538. - 10. * throat);
    let collar = bump(z, 1531., 59.) * bump(r, 48., 40.) * below_jaw;
    let neck = bump(z, 1530., 56.) * below_jaw;
    let sternomastoid = bump(r, 24. + 0.41 * (z - 1502.), 10.5) * neck;
    let trap = bump(z, 1519. - 0.32 * (r - 97.), 31.)
        * bump(r, 86.3, 59.)
        * smooth(r, 23., 72.)
        * smooth(z, 1579., 1536.);
    let anterior = if (1220.0..1510.).contains(&z) {
        chest(r, z) * (1. - female) * smooth(z, 1220., 1260.) * smooth(z, 1510., 1480.)
    } else {
        0.
    } + if (865.0..1350.).contains(&z) {
        abdomen(x, z)
    } else {
        0.
    };
    let lat = 20.5 * wing * back_width - (0.68 * waist + 10.6 * pelvis) * side;
    let depth = 13.4 * waist + 13.1 * pelvis;
    let lumbar = bump(z, 1012., 131.) * bump(r, 47., 76.);
    let dx = lat + 18. * collar * smooth(r, 0., 47.);
    let dy = -front * (depth + anterior)
        + rear * (back(r, z) + 13.95 * lumbar + 0.36 * depth)
        + 0.176 * y * neck
        - 7.8 * sternomastoid * smooth(y, 2., -35.);
    let end = smooth(z, 820., 897.) * smooth(z, 1610., 1570.);
    [x.signum() * dx * end, dy * end, 9.7 * trap * end]
}

pub(crate) fn arm([x, y, z]: Point, axis: f64) -> Point {
    let u = x.abs() - axis;
    // The arm runs obliquely in the construction. A local section is
    // measured perpendicular to its long axis before it is posed.
    let h = z - 0.38 * u;
    let v = y - 8. + 22. * smooth(z, 1183., 930.);
    let outer = smooth(u, 2., 43.);
    let inner = smooth(u, -2., -43.);
    let front = smooth(v, -3., -44.);
    let rear = smooth(v, 0., 41.);
    let cap = bump(h, 1383., 75.);
    let apex = bump(z, 1455., 51.) * bump(u, 29., 52.);
    let cleft = bump(h, 1338. + 0.55 * v, 19.);
    let tri = bump(h, 1283. + 0.26 * v, 72.);
    let biceps = bump(h, 1283., 51.) * bump(u, -6., 34.);
    let fold = bump(h, 1179. - 0.32 * u, 19.);
    let lateral = bump(h, 1093.2 - 0.48 * u, 73.);
    let medial = bump(h, 1129., 49.);
    let crest = bump(u, 20. + 0.19 * (h - 1112.), 15.) * bump(h, 1095., 82.);
    let wrist = bump(z, 977., 55.);
    let brachialis = bump(h, 1227. + 0.15 * u, 42.) * bump(u, 22., 23.);
    let taper = bump(h, 1051., 71.);
    let dx = outer
        * (11. * tri - 14.5 * cap - 1.5 * cleft + 1.5 * lateral + 4.6 * wrist - 3.8 * taper)
        - inner * (3.6 * bump(h, 1270., 54.) + 1.1 * medial + 5. * wrist - 2.8 * taper);
    let dy = rear * (5. * cap + 3.6 * tri - 3. * fold + 8. * medial - 7.3 * taper)
        - front
            * (5. * cap - 4.8 * cleft + 1.2 * biceps - 3. * fold
                + 2.6 * lateral
                + 5. * crest
                + 7.82 * brachialis
                - 6.4 * taper);
    [x.signum() * dx, dy, 0.9 * apex]
}

pub(crate) fn leg([x, y, z]: Point) -> [f64; 2] {
    let u = x.abs() - 96.;
    let front = smooth(y, 0., -55.);
    let rear = smooth(y, 1., 46.);
    let outer = smooth(u, 0., 46.);
    let inner = smooth(u, -2., -39.);
    // Move the broad sweep and posterior heads proximally. The base
    // stations already carry the distal bulge just above the patella.
    let sweep = bump(z, 734. - 0.34 * u, 82.);
    let medial = bump(z, 566.7 - 0.54 * u, 44.);
    let calf = bump(z, 361. + 0.45 * u, 67.);
    let tear = bump(u, -34., 20.) * medial;
    let tendon = bump(u, -17. - 0.25 * (z - 626.), 12.) * bump(z, 628., 64.);
    let ridge = bump(u, 15. + 0.13 * (z - 674.), 26.) * bump(z, 741., 100.);
    let vastus = bump(u, 55., 23.) * sweep;
    let heads = (bump(u, 24., 20.) + bump(u, -18., 18.)) * calf;
    let shaft = bump(u, -13. + 0.10 * (z - 359.), 11.) * bump(z, 337., 113.);
    let ham = (bump(u, 36., 26.) + bump(u, -30., 23.)) * bump(z, 761., 113.);
    let dx = outer * (5. * sweep + 11.5 * calf) - inner * (3. * medial + 1.12 * calf);
    let dy = rear * (15. * heads + 10. * ham)
        - front * (10. * tear + 9. * ridge + 11. * vastus - 1.43 * tendon + 8.8 * shaft);
    // Taper the larger thigh into the hip junction before leaving the
    // limb chart. Both sides of the splice use the same seat field.
    let fade = smooth(z, 900., 830.);
    [x.signum() * dx * fade, dy * fade]
}
