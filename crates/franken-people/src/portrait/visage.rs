//! What only the skin of a head shows: pores that differ from place to place, stubble, freckles,
//! grooves in the lips and the lines that come with age. Everything is read in the rest frame in
//! millimetres and painted on a sheet of its own.
use super::{
    atlas::{Mark, Sheet},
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
    fn at(&self, p: Point, out: Point, [d, recess, _]: Point) -> Mark {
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

        let Ground {
            mut blood,
            mut deep,
            mut melanin,
            mut height,
        } = skin.ground(p, out, 1.15, FACE_TEXEL, 0.);
        height *= 0.75;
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
        if lids > 0.02 {
            // Skin that folds with every blink.
            for a in [0.35, -0.35] {
                let s = 0.8 * (a * u + 0.93 * v) + 0.6 * wander(0.19, 200. * a);
                cut((s - s.round()).abs() / 0.8, 0.2, 0.07 * lids);
            }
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
            // Lines fan out from the outer corner of the eye.
            let (dx, dz) = (r - 46.5, z - 1687.5);
            let far = dx.hypot(dz);
            let fan = lines * smooth(far, 3., 9.) * smooth(far, 27., 14.);
            if fan > 0. {
                let angle = dz.atan2(dx).to_degrees();
                for (a, size) in [(-42., 0.6), (-17., 1.), (8., 0.9), (31., 0.6)] {
                    let off = f64::to_radians(angle - a);
                    if off.abs() < 0.7 {
                        cut(far * off.sin() + 0.8 * jag, 0.45, 0.65 * size * fan);
                    }
                }
            }
            for (h, size) in [(-10., 0.5), (-13.5, 0.6), (-17.5, 0.4)] {
                let line = h + 0.013 * u * u - 0.05 * u + jag;
                let size = size * bell(u, 2., 13.) * broken(9. * h);
                cut(v - line, 0.45, 0.45 * lines * size);
            }
            let frown = r - 8.5 - 0.13 * (v - 10.) + 0.6 * jag;
            cut(frown, 0.7, 0.5 * lines * bell(v, 13., 8.));
            let above_lip = smooth(d, 3.5, 6.5) * smooth(d, 15., 9.) * smooth(r, 27., 16.);
            let s = 0.4 * x + 0.8 * wander(0.1, 610.) + 0.3 * wander(0.31, 20.);
            let size = self.late * above_lip * broken(8.) * smooth(wander(0.27, 44.), -0.6, 0.5);
            cut((s - s.round()).abs() / 0.42, 0.4, 0.4 * size);
        }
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
        Mark {
            gloss: fade(1., sum / weight),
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
            } else if y > -45. || x.abs() > 60. || z < 1574. {
                2
            } else {
                3
            }
        };
        let fine = |part: u8| [0.25, 0.35, 0.7, 1.15][usize::from(part)];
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
            |p, n, m| self.at(p, n, m),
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
                )
            })
            .collect();
        assert!(marks.len() > 60, "{}", marks.len());
        let mean = |f: &dyn Fn(&Mark) -> f64| marks.iter().map(f).sum::<f64>() / marks.len() as f64;
        let light = mean(&|m| m.colour[1]);
        let varies = mean(&|m| (m.colour[1] - light).powi(2)).sqrt();
        [light, varies, -mean(&|m| m.height)]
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
            let (a, b) = (head.at(p, out, [-20., 0., 0.]), below.at(p, out));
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
