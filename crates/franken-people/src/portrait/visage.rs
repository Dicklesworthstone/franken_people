//! What only the skin of a head shows: pores that differ from place to place, stubble, freckles,
//! grooves in the lips and the lines that come with age. Everything is read in the rest frame in
//! millimetres and painted on a sheet of its own.
mod lines;

use super::{
    atlas::{GLOSS_TOP, Mark, Sheet},
    detail::{BODY_TEXEL, Detail, FACE_TEXEL, Ground, bell, edge, near, ragged, spots, strand},
    hair::Growth,
    micro::{grain, patches},
    pack::Part,
    person::CUT_MM,
    pigment::{beard, lip},
};
use crate::{
    Body, Point, Result, Sex,
    math::{dot, length, mul, normals, sub, unit},
    shape::smooth,
};

/// A shallow fold with the rounded bank alongside it, measured at a
/// point of the rest surface. The same atlas follows the blink.
#[derive(Debug, Default, PartialEq)]
struct LidRelief {
    depth: f64,
    ridge: f64,
    flush: f64,
    vein: f64,
    sheen: f64,
}

fn lid_relief([x, y, z]: Point, field: i32, age: f64) -> LidRelief {
    let side = x.signum();
    let u = x.abs() - 32.1;
    let v = z - 1688.3;
    let mut mark = LidRelief::default();
    if !(-15.0..23.0).contains(&u) || v.abs() >= 14. || y >= -44. {
        return mark;
    }
    let [top, bottom] = crate::expression::lid_margins(u, side);
    let upper = v - top > bottom - v;
    let h = if upper { v - top } else { bottom - v };
    // Leave the moist lip, the recess behind it and the exposed white
    // alone. Lashes have their own pigment and sit on the first bank.
    let skin = smooth(y, -44., -69.)
        * smooth(u, -15., -8.5)
        * smooth(u, 23., 10.)
        * smooth(h, 0.38, 1.14)
        * smooth(h, 9., 5.4)
        * smooth(v.abs(), 14., 10.);
    if skin == 0. {
        return mark;
    }
    let field = field.wrapping_add(if side > 0. { 531 } else { 913 });
    let pick = |i| grain(i, field);
    let irregular = |s: f64, k: f64, id| patches([s, 41. * pick(id), 2. * k], 1.);
    let broken = |i| 0.052 + 0.948 * smooth(irregular(u * 0.44, h * 0.36, i), -0.32, 0.28);
    let drift = 0.19 * irregular(0.31 * u, h * 0.23, 1) + 0.089 * irregular(1.37 * u, h * 0.9, 3);
    let mut groove = |at: f64, width: f64, amount: f64| {
        let delta = h - at - drift;
        let depth = skin * amount;
        mark.depth += depth * bell(delta, 0., width);
        mark.ridge += depth * 0.37 * bell(delta, 0.31, 1.77 * width);
    };
    if upper {
        // The hood follows the upper arc and drops into the nasal fold.
        // A fine broken crease slips under the main fold near the temple.
        let arc =
            3.46 - 1.12 * bell(u, -9.6, 5.) + 0.38 * bell(u, 5.3, 5.) - 0.025 * u + 0.13 * side;
        let open = smooth(u, -10., -4.5) * smooth(u, 14., 9.);
        groove(
            arc + 0.08,
            0.36,
            (0.15 + 0.185 * age) * open * (0.69 + 0.31 * broken(4)),
        );
        groove(
            arc - 0.62 + 0.034 * u,
            0.16,
            (0.034 + 0.052 * age) * open * broken(5),
        );
        groove(
            arc + 1.27 - 0.031 * u,
            0.22,
            (0.03 + 0.083 * age) * open * broken(6),
        );
    } else {
        // Fine overlapping folds start under the lower margin. They
        // separate under the pupil, then fan out over the cheek.
        for i in 0..6 {
            let run = f64::from(i);
            let start = -13. + 13. * pick(i + 14);
            let end = 4.7 + 11. * pick(i + 21);
            let reach = smooth(u, start, start + 3.6) * smooth(u, end, end - 4.3);
            let slope = 0.13 * (pick(i + 28) - 0.44);
            let line = 1.21 + run * (0.65 + 0.4 * pick(i + 35)) + slope * u - 0.0048 * u * u
                + 0.39 * irregular(u * 0.171, 0.72 * run, i + 42);
            let size = 0.052 + 0.105 * age + 0.030 * pick(i + 49);
            groove(
                line,
                0.19 + 0.096 * pick(i + 56),
                size * broken(i + 63) * reach,
            );
        }
    }
    // Short, slanting folds cross the longer ones in the thin mobile
    // skin. Use distance from a wandering contour rather than a regular
    // grid. Space the two families differently and stagger their gaps.
    let fine = skin * (if upper { 0.91 } else { 1. }) * (1.19 + 1.34 * age);
    for (i, slant) in [(107, 0.48), (113, -0.74)] {
        let line = irregular(u * 0.47 + slant * h, 1.29 * h - slant * u * 0.39, i);
        let narrow = bell(line, 0., 0.285);
        let amount = fine * broken(i + 1) * 0.052;
        mark.depth += amount * narrow;
        mark.ridge += amount * 0.49 * bell(line, 0.41, 0.30);
    }
    // Short ridges between fine branches. Use distance across the
    // folds rather than head height so the grain turns with each lid.
    // The two lengths and their directions vary across the roll.
    let roll = h + 0.69 * drift;
    let slant = 0.54 * irregular(u * 0.37, roll * 0.19, 122);
    let long = irregular(1.45 * u + slant * roll, 2.36 * roll, 123);
    let short = irregular(3.11 * u - 0.72 * roll, 1.37 * roll + 0.53 * u, 124);
    let grain = (0.78 + 0.54 * age) * skin * (0.51 + 0.49 * broken(125));
    let furrow =
        bell(long + 0.28 * short, 0., 0.162).max(0.74 * bell(short - 0.27 * long, 0., 0.203));
    mark.depth += 0.028 * grain * furrow;
    mark.ridge += 0.023 * grain * (1. - furrow) * (0.85 + 0.15 * short);
    // Isolated glossy patches under the lashes. The troughs interrupt
    // the reflection, the banks pick it up again.
    let oil = irregular(u * 1.91, h * 1.24, 83);
    mark.sheen = skin * (0.39 * oil + 0.65 * broken(94) * bell(h, 1.61, 2.60)) + 1.52 * mark.ridge
        - 1.84 * mark.depth;
    // Scattered fine vessels, broken up by the thickness of the skin.
    // Their colour comes through more readily over the lower roll.
    let thin = skin * if upper { 0.60 } else { 1. };
    let lace = bell(irregular(u * 0.38, h * 0.51, 77), 0., 0.115);
    mark.flush = thin * (0.071 + 0.204 * lace * broken(79));
    mark.vein = thin * 0.27 * broken(81) * bell(irregular(u * 0.19, h * 0.32, 87), 0., 0.14);
    mark
}

// The margins, folds and fine vessels around each eye share a small,
// closely sampled piece of the face sheet. Ease into the coarser skin
// before reaching the cut. Keep the narrow browser charts together.
const LID_SCALE: f64 = 2.06;
const FACE_SCALE: f64 = 1.15;

fn orbit_detail([x, y, z]: Point, edge: usize) -> f64 {
    if edge < 2048 {
        return 0.;
    }
    let u = x.abs() - 32.1;
    let v = z - 1688.3;
    smooth(u.abs(), 20.5, 15.5) * smooth(v.abs(), 15.25, 11.) * smooth(y, -45., -58.)
}

pub(super) struct Visage {
    skin: Detail,
    /// How much beard shows after the last shave.
    stubble: f64,
    /// Finer pores in children.
    pores: f64,
    /// Lines deepen from the middle twenties. Those around the mouth come late.
    lines: f64,
    late: f64,
    scalp: bool,
}

impl Visage {
    pub(super) fn new(body: &Body, growth: &Growth) -> Self {
        let r = &body.person().request;
        let own = |k: i32| grain(r.face as i32, 9101 + k);
        let man = f64::from(u8::from(r.sex == Sex::Male));
        Self {
            skin: Detail::new(body),
            stubble: man * smooth(r.age_years, 16., 26.) * (0.35 + 0.65 * own(0)),
            pores: (0.4 + 0.6 * smooth(r.age_years, 8., 20.)) * (0.75 + 0.5 * own(1)),
            lines: smooth(r.age_years, 24., 72.) * (0.75 + 0.5 * own(2)),
            late: smooth(r.age_years, 48., 82.),
            scalp: growth.style != crate::Hair::None,
        }
    }

    /// The skin at a rest point whose surface faces `out`. `mark` holds the height above the line
    /// between the lips and the depth inside the mouth or nose.
    fn at(&self, p: Point, out: Point, [d, recess, _]: Point, resolution: usize) -> Mark {
        let skin = &self.skin;
        let above = smooth(p[2], 1545., 1578.) * smooth(recess, 0.35, 0.05);
        let ground = skin.ground(p, out, 2.6, BODY_TEXEL, 0.);
        if above == 0. {
            return skin.mark(ground);
        }
        let [x, y, z] = p;
        let r = x.abs();
        let (u, v) = (r - 32.1, z - 1688.3);
        let front = smooth(y, -26., -72.);
        let nose = bell(r, 4., 17.) * smooth(z, 1630., 1640.) * smooth(z, 1692., 1668.) * front;
        let cheek = bell(r, 36., 18.) * bell(z, 1654., 20.) * front;
        let chin = bell(r, 0., 24.) * bell(z, 1590., 17.) * front;
        let forehead = smooth(v, 20., 30.) * front;
        let lids = bell(u, 0., 17.) * bell(v, 0., 9.) * front;
        let lip = lip(p, d);
        let plain = (1. - lip) * (1. - 0.85 * lids);
        // Specular reflectance by region, against the mean of the regions. Weyrich et al. (2006, ACM
        // Transactions on Graphics 25, 1013, figure 15) fitted a Torrance-Sparrow lobe to 149 faces and
        // plot its scale per region; these are the centres read from that plot. Nose and forehead
        // secrete the most sebum. Skin between the regions takes the mean.
        let regions = [
            (nose, 1.16),
            (forehead, 1.035),
            (lids, 1.09),
            (lip, 1.1),
            (cheek, 0.89),
            (chin, 0.87),
        ];
        let (weight, sum) = regions
            .iter()
            .fold((0.2, 0.2), |(w, s), &(m, g)| (w + m, s + m * g));
        let wander = |k: f64, at: f64| patches([x + at, y, z - at], k);

        let detail = orbit_detail(p, resolution);
        // Use the same furrows across the join. Their filter width
        // follows the physical pitch of the receiving sheet.
        let pitch = FACE_TEXEL * (1. - detail * (1. - FACE_SCALE / LID_SCALE));
        let Ground {
            mut blood,
            mut deep,
            mut melanin,
            mut height,
        } = skin.ground(p, out, 1.15, pitch, 0.);
        height *= 0.75 + 0.25 * detail;
        // Pores are widest beside the nose. They show by the shade in them, not by pigment: blood and
        // melanin there drew red-brown specks.
        let oily = (nose + 0.75 * cheek + 0.55 * chin + 0.4 * forehead).min(1.);
        let field = skin.field;
        near(
            p,
            out,
            1.2,
            field.wrapping_add(11),
            0.4 + 0.6 * oily,
            |e, r| {
                let wide = (0.13 + 0.13 * r[0]) * (0.75 + 0.5 * oily);
                let c = self.pores * plain * (0.25 + 0.75 * oily) * bell(length(e), 0., wide);
                height -= 0.06 * c;
                melanin += 0.05 * c;
            },
        );
        near(p, out, 0.6, field.wrapping_add(12), 1., |e, r| {
            let c = self.pores * plain * r[0] * bell(length(e), 0., 0.12);
            height -= 0.014 * c;
            melanin += 0.04 * c;
        });
        // Blood gathers in patches, and fine vessels show beside the nose.
        blood += (0.05 * wander(0.24, 31.) + 0.05 * wander(0.7, 57.)) * (0.4 + cheek + nose);
        let net = bell(wander(0.17, 260.), 0., 0.05) + 0.7 * bell(wander(0.26, 310.), 0., 0.05);
        let worn = (0.6 * nose + 0.5 * cheek) * (0.15 + 0.85 * skin.age);
        blood += 0.55 * net * worn * smooth(wander(0.05, 400.), -0.3, 0.4);

        let sun = front * (0.35 + 0.5 * (cheek + nose).min(1.) + 0.3 * forehead) * plain;
        let ragged = ragged(p);
        let drift = smooth(wander(0.05, 77.), -0.7, 0.5);
        // Freckles gather across the nose and the tops of the cheeks and thin out over the forehead.
        // Most are faint and a few dark. Spread evenly and equally dark they read as a pattern.
        let bridge = front * (0.05 + 0.95 * (cheek + nose).min(1.) + 0.12 * forehead) * plain;
        spots(p, 3.4, field, |d, r| {
            if r[0] < 0.9 * skin.freckles * bridge * (0.3 + drift) {
                melanin += (0.04 + 0.36 * r[1] * r[1]) * edge(d + ragged, 0.4 + 0.75 * r[2], 0.4);
            }
        });
        if skin.age > 0.1 {
            spots(p, 15., field.wrapping_add(1), |d, r| {
                if r[0] < 0.5 * skin.age * sun {
                    let wide = 1.2 + 2.6 * r[2] * r[2];
                    melanin += (0.16 + 0.26 * r[1]) * edge(d + 1.6 * ragged, wide, 0.6);
                }
            });
        }
        spots(p, 34., field.wrapping_add(3), |d, r| {
            if r[0] < 0.4 * skin.moles * plain {
                let spot = edge(d + 0.35 * ragged, 0.55 + 1.1 * r[1] * r[1], 0.3);
                melanin += (0.75 + 0.7 * r[2]) * spot;
                height += 0.3 * smooth(r[2], 0.5, 0.9) * spot;
            }
        });

        // Narrow lines, with a little blood in them.
        let mut crease = 0.;
        let mut cut = |d: f64, width: f64, depth: f64| {
            let c = depth * bell(d, 0., width);
            height -= 0.42 * c;
            crease += c;
        };
        let jag = 0.7 * wander(0.11, 60.);
        if lip > 0. {
            // Short furrows grow from different places on the two rolls.
            // They fan a little and fade before crossing the wet margin.
            let side = if d > 0. { 89 } else { 131 };
            let t = d.abs();
            let u = x * (1. - 0.009 * t) + 0.38 * wander(0.39, 90.);
            let gate = lip * smooth(t, 0.1, 1.2) * smooth(t, 9., 5.5);
            let cell = (u / 1.35).floor() as i32;
            for i in cell - 1..=cell + 1 {
                let sample = |k| grain(i, field.wrapping_add(side + k));
                let start = 0.15 + 2.7 * sample(1);
                let reach = 1.1 + 5.7 * sample(2);
                let fall = smooth(t, start - 0.7, start + 0.5)
                    * smooth(t, start + reach, start + reach - 1.);
                let axis = 1.35 * (f64::from(i) + 0.12 + 0.76 * sample(3));
                let dist = u - axis - 0.17 * (t - start) * (sample(4) - 0.5);
                let depth = gate * fall * (0.05 + 0.15 * sample(5));
                cut(dist, 0.094 + 0.10 * sample(6), depth);
                if sample(7) > 0.58 {
                    let fork = (t - start - reach * 0.38).max(0.);
                    let turn = if sample(8) < 0.5 { -0.26 } else { 0.26 };
                    cut(dist - fork * turn, 0.1, depth * 0.55 * smooth(fork, 0., 1.));
                }
            }
            blood += lip * (0.10 * wander(0.55, 140.) + 0.09 * wander(1.6, 97.));
        }
        if self.lines > 0. && front > 0. {
            let lines = self.lines * front;
            let broken = |at: f64| smooth(wander(0.07, at), -0.75, 0.1);
            for (k, size) in [0.6, 1., 0.9, 0.5].into_iter().enumerate() {
                let k = k as f64;
                let line = 27. + 8.2 * k - 0.0016 * r * r + 3. * wander(0.035, 33. * k) + jag;
                let size = size * broken(71. * k) * bell(r, 0., 34.);
                cut(v - line, 0.7, 0.7 * lines * size);
            }

            // Paired compressions above the bridge break into short
            // satellite folds. Both lengths and pitches differ by side.
            let id = if x < 0. { 341 } else { 349 };
            let high = 10.3 + 6.1 * grain(id, field);
            let frown = r
                - 7.4
                - 2.2 * grain(id + 1, field)
                - (0.052 + 0.14 * grain(id + 2, field)) * (v - high)
                + 0.56 * jag
                + 0.26 * wander(0.41, 770.);
            let varied = 0.33 + 0.67 * broken(54.);
            let deep = lines * varied * bell(v, high, 8.4);
            cut(frown, 0.62, 0.49 * deep);
            cut(frown + 2.24 + 0.44 * wander(0.21, 300.), 0.28, 0.21 * deep);
            let above_lip = smooth(d, 3.5, 6.5) * smooth(d, 15., 9.) * smooth(r, 27., 16.);
            let s = 0.4 * x + 0.8 * wander(0.1, 610.) + 0.3 * wander(0.31, 20.);
            let size = self.late * above_lip * broken(8.) * smooth(wander(0.27, 44.), -0.6, 0.5);
            cut((s - s.round()).abs() / 0.42, 0.4, 0.4 * size);
        }
        // Short creases can be visible on younger adult skin as well.
        let maturity = self.lines + 0.21 * smooth(skin.age, 0., 0.4);
        let broken = lines::folds(p, field, maturity);
        height += broken.ridge - broken.depth;
        crease += 3.1 * broken.depth;
        let sheen = broken.ridge - 1.41 * broken.depth;
        let relief = lid_relief(p, field, self.lines);
        height += relief.ridge - relief.depth;
        blood += relief.flush;
        deep += relief.vein;
        crease += 3.92 * relief.depth;
        blood += 0.2 * crease * (0.5 + 0.5 * skin.clear);
        melanin += 0.1 * crease;

        // Short hairs lie flat on the skin and point down. Their roots show through it.
        let mut ink = [0.; 2];
        let grown = self.stubble * beard(p, lip);
        if grown > 0.02 {
            deep += 0.3 * grown;
            let fringe = bell(d, 12., 6.) * bell(r, 11., 11.);
            let along = [
                (0.17 + 0.33 * fringe) * x.signum() + 0.48 * wander(0.065, 5.),
                0.23 + 0.24 * wander(0.06, 18.),
                -1.,
            ];
            let along = unit(sub(along, mul(out, dot(along, out))));
            near(
                p,
                out,
                1.15,
                field.wrapping_add(13),
                1.4 * grown,
                |root, r| {
                    let long = (0.11 + 0.43 * r[0] * r[0]) * (0.55 + 0.85 * self.stubble);
                    let bend = (r[1] - 0.5) * long * 0.72;
                    let width = 0.07 + 0.03 * r[0];
                    let shown = (0.34 + 0.48 * r[0]) * strand(root, along, out, long, bend, width);
                    let kind = skin.grey(r[1]);
                    ink[kind] = f64::max(ink[kind], shown);
                    height += 0.02 * shown;
                },
            );
        }

        let fade = |a: f64, b: f64| a + above * (b - a);
        let mark = skin.mark(Ground {
            blood: fade(ground.blood, blood),
            deep: above * deep,
            melanin: fade(ground.melanin, melanin),
            height: fade(ground.height, height),
        });
        let mark = skin.under_hair(mark, ink.map(|i| above * i));
        let base = sum / weight;
        let contrast = sheen + relief.sheen + 0.12 * wander(2.2, 28.);
        let room = if contrast >= 0. {
            GLOSS_TOP - base
        } else {
            base
        };
        let gloss = base + room * (contrast / room.max(1e-6)).tanh();
        Mark {
            gloss: fade(1., gloss),
            ..mark
        }
    }

    /// Cut the head into pieces on a sheet of `edge` texels. The face gets the finest texels, and
    /// what hair or lips cover gets few.
    fn sheet(&self, head: &Part, whole: bool, edge: usize) -> Sheet {
        let part = |i: u32| {
            let [x, y, z] = head.rest_mm[i as usize];
            let hidden = whole && z < CUT_MM - 6.;
            if hidden || head.landmarks[i as usize].recess > 0.6 {
                0
            } else if self.scalp && z > 1702. - 0.55 * y {
                1
            } else if orbit_detail([x, y, z], edge) > 0. {
                4
            } else if y > -45. || x.abs() > 60. || z < 1574. {
                2
            } else {
                3
            }
        };
        let fine = |part: u8| [0.25, 0.35, 0.7, FACE_SCALE, LID_SCALE][usize::from(part)];
        Sheet::new(&head.rest_mm, &head.faces, part, fine, edge)
    }

    /// Cut the head into pieces and paint them.
    pub(super) fn paint(
        &self,
        head: &Part,
        whole: bool,
        edge: usize,
    ) -> Result<(Sheet, [Vec<u8>; 2])> {
        let sheet = self.sheet(head, whole, edge);
        let out = normals(&head.rest_mm, &head.faces);
        let marks: Vec<Point> = head
            .landmarks
            .iter()
            .map(|m| [m.height_mm, m.recess, 0.])
            .collect();
        let images = sheet.paint(
            &head.rest_mm,
            &head.rest_mm,
            &out,
            &marks,
            &head.faces,
            |p, n, m| self.at(p, n, m, edge),
        )?;
        Ok((sheet, images))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EXAMPLE_ADULT, parse, portrait::pack};

    fn visage(who: &str) -> Visage {
        let body = Body::fit(&parse(who).unwrap()).unwrap();
        Visage::new(&body, &Growth::new(&body))
    }
    fn head() -> &'static Part {
        let parts = pack::parts().unwrap();
        parts.iter().find(|p| p.sections[0].name == "face").unwrap()
    }
    /// Mean light, its variation and mean depth over rest points of the face that `keep` picks.
    fn over(who: &str, keep: impl Fn(Point) -> bool) -> [f64; 3] {
        let (one, head) = (visage(who), head());
        let out = normals(&head.rest_mm, &head.faces);
        let marks: Vec<_> = (0..head.rest_mm.len())
            .filter(|&i| {
                keep(head.rest_mm[i]) && out[i][1] < -0.2 && head.landmarks[i].recess < 0.01
            })
            .map(|i| {
                one.at(
                    head.rest_mm[i],
                    out[i],
                    [head.landmarks[i].height_mm, 0., 0.],
                    4096,
                )
            })
            .collect();
        assert!(marks.len() > 60, "{}", marks.len());
        let mean = |f: &dyn Fn(&Mark) -> f64| marks.iter().map(f).sum::<f64>() / marks.len() as f64;
        let light = mean(&|m| m.colour[1]);
        let varies = mean(&|m| (m.colour[1] - light).powi(2)).sqrt();
        [light, varies, -mean(&|m| m.height)]
    }

    #[test]
    fn lid_folds_follow_the_dry_skin_and_deepen_with_age() {
        for side in [-1., 1.] {
            let mut depth = [0.; 2];
            let mut varies = false;
            for i in -20..=20 {
                let u = f64::from(i) * 0.5;
                let [upper, lower] = crate::expression::lid_margins(u, side);
                let p = |v| [side * (32.1 + u), -73., 1688.3 + v];
                for v in [upper, lower, 0.5 * (upper + lower)] {
                    assert_eq!(lid_relief(p(v), 23, 1.), LidRelief::default());
                }
                for j in 0..=36 {
                    let d = f64::from(j) * 0.2;
                    for v in [upper + d, lower - d] {
                        let point = p(v);
                        let first = lid_relief(point, 23, 0.);
                        let aged = lid_relief(point, 23, 1.);
                        assert_eq!(first, lid_relief(point, 23, 0.));
                        varies |= first != lid_relief(point, 71, 0.);
                        assert!(first.depth <= aged.depth && aged.depth.is_finite());
                        depth[0] += first.depth;
                        depth[1] += aged.depth;
                    }
                }
            }
            assert!(varies && depth[0] > 0. && depth[1] > depth[0]);
        }
        for point in [[31., 52., 1680.], [67., -73., 1685.], [28., -69., 1640.]] {
            assert_eq!(lid_relief(point, 23, 1.), LidRelief::default());
        }
    }

    /// Count actual allocated texels, including tilted and curved triangles,
    /// on dry skin inside both orbits and on the cheek for comparison.
    #[test]
    fn each_lid_gets_finer_texels_than_the_cheek() {
        let (one, head) = (visage("30y man 180cm 75kg face 3"), head());
        let sheet = one.sheet(head, true, 4096);
        let mut sampled = [[0.; 2]; 3];
        for (i, f) in head.faces.iter().enumerate() {
            let [a, b, c] = f.map(|j| head.rest_mm[j as usize]);
            let [x, y, z] = a;
            if y > -55. || f.iter().any(|&j| head.landmarks[j as usize].recess > 0.01) {
                continue;
            }
            let slot = if orbit_detail(a, 4096) == 1. {
                usize::from(x > 0.)
            } else if (24.0..45.).contains(&x.abs()) && (1640.0..1665.).contains(&z) {
                2
            } else {
                continue;
            };
            let (piece, _) = sheet.piece(i);
            let [[u, v], [s, t], [l, m]] = [a, b, c].map(|p| sheet.uv(piece, p));
            sampled[slot][0] += length(crate::math::cross(sub(b, a), sub(c, a)));
            sampled[slot][1] += ((s - u) * (m - v) - (t - v) * (l - u)).abs() * 4096. * 4096.;
        }
        let pitch = sampled.map(|[area, texels]| {
            assert!(area > 100. && texels > 0.);
            (area / texels).sqrt()
        });
        assert!(pitch[2] < FACE_TEXEL, "{pitch:?}");
        for lid in &pitch[..2] {
            assert!(*lid < 0.7 * pitch[2], "{pitch:?}");
        }
    }

    /// An ear curls over itself, but each bit of its skin needs paint of its own.
    #[test]
    fn every_bit_of_the_head_has_a_place_of_its_own_on_the_sheet() {
        let (one, head) = (visage("30y man 180cm 75kg face 3"), head());
        let sheet = one.sheet(head, true, 2048);
        let [together, once] = sheet.covered(&head.rest_mm, &head.faces);
        assert!((together / once - 1.).abs() < 0.002, "{together} {once}");
        assert!(once > 0.4 * 2048. * 2048., "{once}");
    }

    /// The two sheets meet at the neck, so both have to say the same there.
    #[test]
    fn head_and_body_agree_where_they_meet() {
        let body = Body::fit(&parse(EXAMPLE_ADULT).unwrap()).unwrap();
        let (head, below) = (Visage::new(&body, &Growth::new(&body)), Detail::new(&body));
        for i in 0..500 {
            let turn = f64::from(i) * 0.7;
            let p = [
                60. * turn.sin(),
                -14.5 - 60. * turn.cos(),
                1534. + 0.02 * f64::from(i),
            ];
            let out = [turn.sin(), -turn.cos(), 0.];
            let (a, b) = (head.at(p, out, [-20., 0., 0.], 4096), below.at(p, out));
            assert_eq!((a.colour, a.height), (b.colour, b.height), "{p:?}");
        }
    }

    #[test]
    fn stubble_grows_on_men_only() {
        let chin = |p: Point| p[0].abs() < 35. && p[2] > 1580. && p[2] < 1604.;
        let brow = |p: Point| p[0].abs() < 35. && p[2] > 1720. && p[2] < 1745.;
        let shade = |who: &str| over(who, chin)[1] / over(who, brow)[1];
        let man = shade("30y man 180cm 75kg face 3");
        assert!(man > 1.8, "{man}");
        assert!(shade("30y woman 180cm 75kg face 3") < 1.5);
        assert!(shade("12y boy 150cm 40kg face 3") < 1.5);
    }

    #[test]
    fn age_draws_lines_and_nothing_leaves_the_sheet_s_range() {
        let brow = |p: Point| p[0].abs() < 35. && p[2] > 1710. && p[2] < 1745.;
        let depth = |who: &str| over(who, brow)[2];
        assert!(depth("75y woman 162cm 62kg face 2") > 1.5 * depth("22y woman 162cm 62kg face 2"));
        for who in ["75y woman 162cm 62kg face 2", "30y man 180cm 75kg face 3"] {
            let [light, varies, _] = over(who, |_| true);
            assert!(
                (0.88..1.02).contains(&light) && varies < 0.2,
                "{who} {light} {varies}"
            );
        }
    }
}
