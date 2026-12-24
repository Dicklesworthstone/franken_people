//! Air widens the trunk. The front of the ribs rises and comes forward, their sides open a
//! little, and the belly only comes forward, as De Groote and others 1997 measured. The weight
//! of a channel is the volume in litres by which it widens the trunk.
use super::Pair;
use crate::{
    Body,
    basis::Region,
    math::{add, dist, mul, volume},
    shape::smooth,
};

/// Share of the ribs in a quiet breath. It was 0.59 in seated men and 0.63 in seated women (Mendes
/// and others 2020), and is greatest when standing (Verschakelen and Demedts 1995). How much
/// greater is our choice.
const RIBS: f64 = 0.65;

pub(super) fn weights(litres: f64) -> [f64; 2] {
    [RIBS * litres, (1. - RIBS) * litres]
}

/// How far one litre of air shifts both `ends` of the drawn breastbone, in the bind posture. The bone
/// is stiff and lies under the skin along its whole length, so it takes the straight line that comes
/// closest to the shifts of the skin beside it.
pub(super) fn breastbone(body: &Body, pair: &Pair, ends: [[f64; 3]; 2]) -> [[f64; 3]; 2] {
    const STEPS: usize = 8;
    let (mut mean, mut slope, mut spread) = ([0.; 3], [0.; 3], 0.);
    for k in 0..=STEPS {
        let t = k as f64 / STEPS as f64;
        let at = add(mul(ends[0], 1. - t), mul(ends[1], t));
        let away = |&(i, _): &(u32, _)| dist(body.basis.points[i as usize], at);
        let near = (pair.0[0].iter()).min_by(|a, b| away(a).total_cmp(&away(b)));
        let skin = near.map_or([0.; 3], |(_, d)| [0., RIBS * d[1], RIBS * d[2]]);
        mean = add(mean, mul(skin, 1. / (STEPS + 1) as f64));
        slope = add(slope, mul(skin, t - 0.5));
        spread += (t - 0.5).powi(2);
    }
    [-0.5, 0.5].map(|t| add(mean, mul(slope, t / spread)))
}

/// Direction of both motions at a point of the 1800 mm form, in units that `fit` scales.
fn motion([x, y, z]: [f64; 3]) -> [[f64; 3]; 2] {
    // Around the trunk, with the front at one and the back at minus one.
    let (u, v) = (x / 160., (y + 5.) / 115.);
    let round = u.hypot(v).max(1e-9);
    let (side, front) = (u / round, -v / round);
    let ribs = smooth(z, 1090., 1235.) * smooth(z, 1505., 1410.) * smooth(front, -0.8, 0.3);
    let belly = smooth(z, 895., 1015.) * smooth(z, 1275., 1140.) * smooth(front, -0.1, 0.75);
    // Near the armpit the skin belongs to the arm as well, which does not move.
    let open = 0.4 * side * smooth(z, 1360., 1270.);
    let ahead = smooth(front, -0.4, 0.9);
    [
        [open, -0.8 * ahead, 0.6 * ahead].map(|d| d * ribs),
        [0., -belly, 0.],
    ]
}

pub(super) fn fit(body: &Body) -> Pair {
    let mut pair = Pair::default();
    for (i, region) in body.basis.regions.iter().enumerate() {
        if *region != Region::Body {
            continue;
        }
        let moved = motion(body.basis.points[i].map(|v| v * 1000.));
        for (list, delta) in pair.0.iter_mut().zip(moved) {
            if delta != [0.; 3] {
                list.push((i as u32, delta));
            }
        }
    }
    // The change of volume is all but straight in the size of so small a motion. Half a litre
    // is a usual breath.
    const LITRES: f64 = 0.5;
    let before = volume(&body.vertices, body.triangles());
    for list in &mut pair.0 {
        let mut size = 0.004;
        for _ in 0..4 {
            let mut points = body.vertices.clone();
            for &(i, d) in list.iter() {
                points[i as usize] = add(points[i as usize], mul(d, size));
            }
            size *= LITRES / (1000. * (volume(&points, body.triangles()) - before));
        }
        for (_, d) in list {
            *d = mul(*d, size / LITRES);
        }
    }
    pair
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, EXAMPLE_CHILD, Pose, math::sub, parse};

    #[test]
    fn a_breath_widens_the_trunk_by_its_volume() {
        for (text, litres) in [
            (EXAMPLE_ADULT, 0.5),
            (EXAMPLE_CHILD, 0.25),
            ("55y man 175cm 120kg", 0.5),
            ("30y woman 160cm 48kg", 0.4),
        ] {
            let b = Body::fit(&parse(text).unwrap()).unwrap();
            let mut pose = Pose::preset("stand").unwrap();
            let at =
                |frame: &crate::Frame| 1000. * volume(&b.skin_frame(frame).unwrap(), b.triangles());
            let still = at(&b.pose(&pose).unwrap());
            pose.breath_l = litres;
            let mut frame = b.pose(&pose).unwrap();
            let full = at(&frame);
            // The same skeleton without the air. The breath also lifts the shoulders, which
            // creases the skin there.
            frame.breath_l = 0.;
            let lifted = at(&frame);
            let gain = full - lifted;
            assert!(
                (gain / litres - 1.).abs() < 0.05,
                "{text}: {gain} l of {litres}"
            );
            let crease = lifted - still;
            assert!(
                crease.abs() < 0.1 * litres,
                "{text}: {crease} l of {litres}"
            );
        }
    }

    /// De Groote and others 1997: ribs 3 to 5 mm up and forward and 1 to 2 mm to the side, belly
    /// forward alone. They measured seated adults of usual size at rest.
    #[test]
    fn ribs_rise_and_the_belly_comes_forward() {
        let b = Body::fit(&parse("30y man 178cm 74kg").unwrap()).unwrap();
        let all = b.envelope_bind(b.envelope_weights(&{
            let mut frame = b.bind_frame();
            frame.breath_l = 0.5;
            frame
        }));
        let most = |inside: &dyn Fn([f64; 3]) -> bool, axis: usize| {
            (0..b.vertices.len())
                .filter(|&i| b.basis.regions[i] == Region::Body)
                .filter(|&i| inside(b.basis.points[i].map(|v| v * 1000.)))
                .map(|i| 1000. * sub(all[i], b.vertices[i])[axis].abs())
                .fold(0., f64::max)
        };
        let chest = |[x, y, z]: [f64; 3]| x.abs() < 60. && y < 0. && (1290.0..1400.).contains(&z);
        let flank =
            |[x, y, z]: [f64; 3]| x.abs() > 130. && y.abs() < 40. && (1200.0..1290.).contains(&z);
        let navel = |[x, y, z]: [f64; 3]| x.abs() < 40. && y < 0. && (1040.0..1090.).contains(&z);
        let ribs = most(&chest, 1).hypot(most(&chest, 2));
        assert!((3.0..5.).contains(&ribs), "ribs {ribs} mm");
        let open = most(&flank, 0);
        assert!((1.0..2.).contains(&open), "side {open} mm");
        let [across, ahead, up] = [0, 1, 2].map(|k| most(&navel, k));
        assert!(
            ahead > 2. && ahead > 8. * across && ahead > 4. * up,
            "{across} {ahead} {up}"
        );
    }

    #[test]
    fn a_breath_stays_in_the_trunk() {
        let b = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let mut frame = b.bind_frame();
        frame.breath_l = 0.6;
        let all = b.envelope_bind(b.envelope_weights(&frame));
        for (i, (a, was)) in all.iter().zip(&b.vertices).enumerate() {
            if b.basis.regions[i] != Region::Body {
                assert_eq!(a, was);
            }
        }
    }
}
