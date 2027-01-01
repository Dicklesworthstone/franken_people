//! Conserve the amount of tissue carried by each lip. The local area
//! estimate in expression/mouth shapes individual actions. A mix of
//! actions on a fitted lip has a different area again, especially when
//! it is pressed and pulled at the same time.
use super::{Acting, Bend, Driver, Part, share};
use crate::face::EYE_CENTRE;
use crate::{
    Point,
    expression::Channel,
    math::{Q, add, cross, dot, mul, rot, sub},
    shape::smooth,
};

// Columns in the Sculta mouth chart. Follow the same tissue from the
// front skin to the returning wall, even when the mouth turns or opens.
const ACROSS: usize = 19;
const ROWS: usize = 5;
const WALL: usize = ACROSS * ROWS;
const COUNT: usize = 2 * WALL;
// Height measured from the seam, in the fitted head chart (mm).
const START: f64 = 1.8;
const END: f64 = 8.6;
const NAMES: [&str; 2] = ["upper_lip.thickness", "lower_lip.thickness"];

#[derive(Clone, Copy)]
struct Site {
    indices: [usize; 3],
    weights: Point,
}

impl Site {
    fn sum(self, value: impl Fn(usize) -> Point) -> Point {
        self.indices
            .into_iter()
            .zip(self.weights)
            .fold([0.; 3], |p, (i, w)| add(p, mul(value(i), w)))
    }
}

fn chart(acting: &Acting<'_>, part: &Part, mapped: &[Point], sign: f64) -> Option<Vec<Site>> {
    // Columns run in the fitted head frame. A single chart in the authoring
    // frame includes the sulcus of a short lip and can miss the base of a
    // long lip after the local fitting stretch.
    let eye = |s: f64| {
        super::seat(
            acting.body,
            [s * EYE_CENTRE[0], EYE_CENTRE[1], EYE_CENTRE[2]],
        )
    };
    let [left, right] = [eye(1.), eye(-1.)];
    let mid = 0.5 * (left[0] + right[0]);
    let scale = (left[0] - right[0]) / (2. * EYE_CENTRE[0]);
    let columns: [_; ACROSS] = std::array::from_fn(|k| {
        let u = 2. * k as f64 - (ACROSS - 1) as f64;
        let line = acting.fit.margin(u);
        (mid + u * scale, line[2])
    });
    let hmin = columns.iter().map(|c| c.1).fold(f64::INFINITY, f64::min) - scale * END;
    let hmax = columns
        .iter()
        .map(|c| c.1)
        .fold(f64::NEG_INFINITY, f64::max)
        + scale * END;
    let mut depth = [f64::INFINITY; COUNT];
    let mut pins = [None; COUNT];
    for &f in &part.faces {
        let indices = f.map(|i| i as usize);
        if !indices
            .iter()
            .any(|&i| part.rest_mm[i][1] < -63. && part.landmarks[i].height_mm.abs() < 18.)
        {
            continue;
        }
        let [a, b, c] = indices.map(|i| mapped[i]);
        if a[2].max(b[2]).max(c[2]) < hmin || a[2].min(b[2]).min(c[2]) > hmax {
            continue;
        }
        let [u, v] = [sub(b, a), sub(c, a)];
        let det = u[0] * v[2] - u[2] * v[0];
        if det == 0. {
            continue;
        }
        let wall = if det < 0. { WALL } else { 0 };

        let lo = a[0].min(b[0]).min(c[0]);
        let hi = a[0].max(b[0]).max(c[0]);
        if hi < columns[0].0 || lo > columns[ACROSS - 1].0 {
            continue;
        }
        for (k, &(x, z)) in columns.iter().enumerate() {
            if x < lo || x > hi {
                continue;
            }
            let dx = x - a[0];
            for row in 0..ROWS {
                let h = z + sign * scale * (START + (END - START) * row as f64 / (ROWS - 1) as f64)
                    - a[2];
                let l = (dx * v[2] - h * v[0]) / det;
                let r = (h * u[0] - dx * u[2]) / det;
                if l < 0. || r < 0. || l + r > 1. {
                    continue;
                }
                let j = wall + row * ACROSS + k;
                let y = a[1] + l * u[1] + r * v[1];
                if y < depth[j] {
                    pins[j] = Some(Site {
                        indices,
                        weights: [1. - l - r, l, r],
                    });
                    depth[j] = y;
                }
            }
        }
    }
    // Interpolating the chart requires a site on each wall. A missing
    // wall leaves the authored response in place.
    pins.into_iter().collect()
}

/// Sum the signed volumes of the material cells before measuring magnitude. Split each cell along the
/// same body diagonal, so common faces cancel between neighbours.
fn volume(p: &[Point]) -> f64 {
    let mut total = 0.;
    for i in 0..WALL - ACROSS {
        if i % ACROSS == ACROSS - 1 {
            continue;
        }
        let a = p[i];
        let g = sub(p[i + WALL + ACROSS + 1], a);
        let [b, c, d, e, f, h] =
            [1, 1 + ACROSS, ACROSS, ACROSS + WALL, WALL, WALL + 1].map(|k| sub(p[i + k], a));
        let fan = add(
            add(cross(b, sub(c, h)), cross(d, sub(e, c))),
            cross(f, sub(h, e)),
        );
        total += dot(g, fan);
    }
    total.abs() / 6.
}

// Store both the displacement and the portion the jaw carries, including
// the vertex weights inside the interpolation. Using the mean weight on
// a triangle with a sliding edge can pull the inner wall off the jaw.
#[derive(Clone, Copy)]
struct Field {
    all: Point,
    jaw: Point,
}

impl Field {
    fn turned(self, q: Q) -> Point {
        add(self.all, sub(rot(q, self.jaw), self.jaw))
    }
    fn include(&mut self, r: Self, w: f64) {
        self.all = add(self.all, mul(r.all, w));
        self.jaw = add(self.jaw, mul(r.jaw, w));
    }
}

fn balance(
    acting: &Acting<'_>,
    part: &Part,
    mapped: &[Point],
    bends: &[Bend],
    sites: &[Site],
    basis: &[Point],
) -> Vec<f64> {
    let read = |at: &dyn Fn(usize) -> Point| {
        sites
            .iter()
            .map(|&s| Field {
                all: s.sum(at),
                jaw: s.sum(|i| mul(at(i), share(part, i, acting.jaw))),
            })
            .collect::<Vec<_>>()
    };
    let origin = acting.fit.jaw();
    let rest = read(&|i| sub(mapped[i], origin));
    let target = volume(&rest.iter().map(|r| r.all).collect::<Vec<_>>());
    let unit = read(&|i| basis[i]);
    let motions: Vec<(Channel, Vec<Field>)> = bends
        .iter()
        .filter_map(|b| {
            let Driver::Face(c) = b.driver else {
                return None;
            };
            let delta = read(&|i| b.shift[i]);
            delta.iter().any(|v| v.all != [0.; 3]).then_some((c, delta))
        })
        .collect();
    let mut work = rest.clone();
    let mut posed = vec![[0.; 3]; COUNT];
    acting
        .samples
        .iter()
        .map(|s| {
            work.copy_from_slice(&rest);
            let mut active = false;
            for (c, delta) in &motions {
                let w = c.weight(&s.frame.strengths);
                if w != 0. {
                    active = true;
                    for (out, &d) in work.iter_mut().zip(delta) {
                        out.include(d, w);
                    }
                }
            }
            if !active {
                return 0.;
            }
            let q = s.frame.local[acting.jaw as usize];
            for (p, &at) in posed.iter_mut().zip(&work) {
                *p = at.turned(q);
            }
            let before = volume(&posed);
            for (p, &step) in posed.iter_mut().zip(&unit) {
                *p = add(*p, step.turned(q));
            }
            // All offsets before skinning are parallel. The response in
            // volume is linear for a fixed jaw and close to linear on a slide.
            let gain = volume(&posed) - before;
            if gain <= 0. {
                return 0.;
            }
            let amount = (target - before) / gain;
            // The sampled strip transfers some stretch beyond its edges.
            // Leave part of that motion in the cheeks. Limit the additional
            // travel of the outer lip in proportion to the amount of tissue.
            let travel = (0.18 * target / gain).clamp(0.75, 1.35);
            (0.84 * amount).clamp(-travel, travel)
        })
        .collect()
}

pub(super) fn add_thickness(
    acting: &Acting<'_>,
    part: &Part,
    mapped: &[Point],
    normals: &[Point],
    out: &mut Vec<Bend>,
) {
    if !acting.active.iter().any(|c| c.of_mouth()) {
        return;
    }
    for (i, sign) in [1., -1.].into_iter().enumerate() {
        let Some(sites) = chart(acting, part, mapped, sign) else {
            continue;
        };
        // Leave the seal, teeth and lining where the actions put them.
        let basis: Vec<_> = part
            .rest_mm
            .iter()
            .zip(&part.landmarks)
            .map(|(&[x, y, _], m)| {
                let d = m.height_mm * sign;
                let a = (1. - m.recess)
                    * smooth(y, -65., -84.)
                    * smooth(x.abs(), 24., 17.)
                    * smooth(d, 0.75, 2.4)
                    * smooth(d, 16., 10.);
                [0., -a, 0.]
            })
            .collect();
        let curve = balance(acting, part, mapped, out, &sites, &basis);
        if curve.iter().any(|x| x.abs() > 1e-6) {
            let drive = Driver::Lip(NAMES[i], curve.into());
            out.push(Bend::driven(drive, part, mapped, normals, basis));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Body, EXAMPLE_ADULT, Pose, Sample,
        math::axis,
        parse,
        portrait::{mesh, pack},
    };

    #[test]
    fn tissue_volume_survives_rotation_shear_and_reflection() {
        let q = axis([1., 0., 0.], 32.);
        for thickness in [0., 2.5, 6.] {
            for direction in [-1., 1.] {
                let cells: Vec<_> = (0..COUNT)
                    .map(|i| {
                        let column = (i % ACROSS) as f64;
                        let row = (i % WALL / ACROSS) as f64;
                        let wall = (i / WALL) as f64;
                        let p = [
                            2. * column + 0.5 * row,
                            thickness * wall + 0.1 * column,
                            3. * row * direction,
                        ];
                        add(rot(q, p), [32., -90., 1619.])
                    })
                    .collect();
                let expected = 6. * thickness * ((ACROSS - 1) * (ROWS - 1)) as f64;
                assert!((volume(&cells) - expected).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn pressed_smiles_use_both_walls_and_return_to_rest() {
        let face = &pack::parts().unwrap()[2];
        for request in [
            EXAMPLE_ADULT,
            "26y woman 165cm 60kg",
            "26y woman 165cm 60kg face 256",
        ] {
            let body = Body::fit(&parse(request).unwrap()).unwrap();
            let mapped = mesh::fitted(&body, face);
            let mut pose = Pose::default();
            pose.express("corner_pull=1").unwrap();
            pose.express("lip_press=1").unwrap();
            let samples = [
                Sample {
                    time_s: 0.,
                    frame: body.pose(&pose).unwrap(),
                },
                Sample {
                    time_s: 1.,
                    frame: body.pose(&Pose::default()).unwrap(),
                },
            ];
            let acting = Acting::new(&body, face, &samples).unwrap();
            for sign in [-1., 1.] {
                let sites = chart(&acting, face, &mapped, sign).unwrap();
                assert_eq!(sites.len(), COUNT);
                for (front, back) in sites[..WALL].iter().zip(&sites[WALL..]) {
                    let f = front.sum(|i| mapped[i]);
                    let b = back.sum(|i| mapped[i]);
                    assert!(
                        f[1] < b[1] && (f[0] - b[0]).abs() < 1e-9 && (f[2] - b[2]).abs() < 1e-9
                    );
                }
            }
            let bends = acting.bends(face, &mapped);
            for lip in NAMES {
                let bend = bends.iter().find(|b| b.driver.name() == lip).unwrap();
                let amplitude = bend.driver.weight(0, &samples[0]);
                assert!(
                    amplitude.abs() > 0. && amplitude.abs() < 0.95,
                    "{request} {lip} {amplitude}"
                );
                assert_eq!(bend.driver.weight(1, &samples[1]), 0.);
                for (&p, m) in bend.shift.iter().zip(&face.landmarks) {
                    assert_eq!([p[0], p[2]], [0.; 2]);
                    if m.height_mm.abs() <= 0.75 {
                        assert_eq!(p, [0.; 3])
                    }
                }
            }
        }
    }
}
