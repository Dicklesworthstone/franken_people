//! Limbs that touch each other. Each link gets one or two round bars inside its skin, and the
//! bars of two links that share no joint cannot pass through each other.
use crate::{Person, refused, vec3};
use franken_people::Result;
use fs_ga::{Se3, Vec3};

/// Where a bar starts and ends along its link.
const ENDS: [f64; 2] = [0.15, 0.85];
/// Half the height of the slice of skin that gives the radius.
const SLICE: f64 = 0.06;
/// A slice this much wider than deep gets two bars side by side.
const WIDE: f64 = 1.4;

/// A round bar with a radius at each end, in the axes of its link.
#[derive(Debug, Clone, Copy)]
struct Bar {
    link: usize,
    ends: [(Vec3, f64); 2],
}

/// The closest spots of two bars. `gap` is negative when they overlap.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Meeting {
    pub links: [usize; 2],
    pub bars: [usize; 2],
    pub gap: f64,
    /// On the surface of each bar, in the axes of its link.
    pub local: [Vec3; 2],
    /// From the second bar to the first, in the world.
    pub normal: Vec3,
}

pub(crate) struct Limbs {
    bars: Vec<Bar>,
    /// Pairs of bars that may meet, and the overlap they start with.
    pairs: Vec<(usize, usize, f64)>,
}

fn axis(v: Vec3, i: usize) -> f64 {
    [v.x, v.y, v.z][i]
}

/// One or two bars along the longest side of the skin of a link.
fn bars(link: usize, skin: &[Vec3]) -> Vec<Bar> {
    let span = |points: &mut dyn Iterator<Item = f64>| {
        points.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
            (lo.min(x), hi.max(x))
        })
    };
    let all: [(f64, f64); 3] = std::array::from_fn(|i| span(&mut skin.iter().map(|p| axis(*p, i))));
    let length = |i: usize| all[i].1 - all[i].0;
    let long = (0..3)
        .max_by(|a, b| length(*a).total_cmp(&length(*b)))
        .expect("three axes");
    // Centre, half width and half depth of the slice at each end, and the axis of its width.
    let slices = ENDS.map(|share| {
        let at = all[long].0 + share * length(long);
        let near = |p: &&Vec3| (axis(**p, long) - at).abs() < SLICE * length(long);
        let side = [(long + 1) % 3, (long + 2) % 3]
            .map(|i| (i, span(&mut skin.iter().filter(near).map(|p| axis(*p, i)))));
        let half = |k: usize| 0.5 * (side[k].1.1 - side[k].1.0);
        let (wide, deep) = if half(0) > half(1) { (0, 1) } else { (1, 0) };
        let mut centre = [0.; 3];
        centre[long] = at;
        for (i, (lo, hi)) in side {
            centre[i] = 0.5 * (lo + hi);
        }
        (centre, side[wide].0, half(wide), half(deep))
    });
    if slices.iter().any(|s| !s.2.is_finite() || !s.3.is_finite()) {
        return Vec::new();
    }
    let pair = slices.iter().any(|s| s.2 > WIDE * s.3);
    let signs: &[f64] = if pair { &[-1., 1.] } else { &[0.] };
    signs
        .iter()
        .map(|sign| Bar {
            link,
            ends: slices.map(|(mut centre, wide, half, deep)| {
                centre[wide] += sign * (half - deep);
                (vec3(centre), deep)
            }),
        })
        .collect()
}

/// Shares along two straight lines, from 0 to 1, at which they are closest.
fn closest(a: [Vec3; 2], b: [Vec3; 2]) -> (f64, f64) {
    let (u, v, w) = (a[1] - a[0], b[1] - b[0], a[0] - b[0]);
    let (uu, uv, vv, uw, vw) = (u.dot(u), u.dot(v), v.dot(v), u.dot(w), v.dot(w));
    let across = uu * vv - uv * uv;
    let s = if across > 1e-9 * uu * vv {
        ((uv * vw - vv * uw) / across).clamp(0., 1.)
    } else {
        0.5
    };
    let t = ((uv * s + vw) / vv).clamp(0., 1.);
    ((((uv * t) - uw) / uu).clamp(0., 1.), t)
}

impl Limbs {
    /// Bars for a person whose links start at `at`.
    pub(crate) fn new(person: &Person, at: &[Se3]) -> Result<Self> {
        let skin = person.link_skin()?;
        let bars: Vec<Bar> = skin
            .iter()
            .enumerate()
            .flat_map(|(link, points)| {
                bars(link, &points.iter().map(|p| vec3(*p)).collect::<Vec<_>>())
            })
            .collect();
        let above = |link: usize| person.bones[link].parent;
        let mut pairs = Vec::new();
        for (i, a) in bars.iter().enumerate() {
            for (j, b) in bars.iter().enumerate().skip(i + 1) {
                if a.link != b.link
                    && above(a.link) != Some(b.link)
                    && above(b.link) != Some(a.link)
                {
                    pairs.push((i, j, 0.));
                }
            }
        }
        let mut limbs = Self { bars, pairs };
        let starts: Vec<f64> = limbs
            .pairs
            .iter()
            .map(|p| Ok(limbs.meet(*p, at)?.map_or(0., |m| (-m.gap).max(0.))))
            .collect::<Result<_>>()?;
        for (pair, start) in limbs.pairs.iter_mut().zip(starts) {
            pair.2 = start;
        }
        Ok(limbs)
    }

    fn meet(&self, (i, j, slack): (usize, usize, f64), at: &[Se3]) -> Result<Option<Meeting>> {
        let bars = [self.bars[i], self.bars[j]];
        let mut ends = [[Vec3::new(0., 0., 0.); 2]; 2];
        for (ends, bar) in ends.iter_mut().zip(&bars) {
            for (end, (p, _)) in ends.iter_mut().zip(bar.ends) {
                *end = at[bar.link].transform_point(p).map_err(refused)?;
            }
        }
        let (s, t) = closest(ends[0], ends[1]);
        let spot = |k: usize, s: f64| ends[k][0] + (ends[k][1] - ends[k][0]).scale(s);
        let radius = |k: usize, s: f64| bars[k].ends[0].1 * (1. - s) + bars[k].ends[1].1 * s;
        let apart = spot(0, s) - spot(1, t);
        let distance = apart.norm();
        if distance < 1e-6 {
            return Ok(None);
        }
        let normal = apart.scale(1. / distance);
        let (ra, rb) = (radius(0, s), radius(1, t));
        let local = |k: usize, p: Vec3| {
            at[bars[k].link]
                .inverse()
                .and_then(|back| back.transform_point(p))
                .map_err(refused)
        };
        Ok(Some(Meeting {
            links: [bars[0].link, bars[1].link],
            bars: [i, j],
            gap: distance - ra - rb + slack,
            local: [
                local(0, spot(0, s) - normal.scale(ra))?,
                local(1, spot(1, t) + normal.scale(rb))?,
            ],
            normal,
        }))
    }

    /// The deepest meeting of each two links that are closer than `within`.
    pub(crate) fn meetings(&self, at: &[Se3], within: f64) -> Result<Vec<Meeting>> {
        let mut out: Vec<Meeting> = Vec::new();
        for pair in &self.pairs {
            let Some(m) = self.meet(*pair, at)?.filter(|m| m.gap <= within) else {
                continue;
            };
            match out.iter_mut().find(|o| o.links == m.links) {
                Some(o) if o.gap <= m.gap => {}
                Some(o) => *o = m,
                None => out.push(m),
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closest_spots_of_two_lines_are_found() {
        let v = Vec3::new;
        let cross = closest(
            [v(-1., 0., 0.), v(1., 0., 0.)],
            [v(0.5, -1., 2.), v(0.5, 3., 2.)],
        );
        assert!((cross.0 - 0.75).abs() < 1e-12 && (cross.1 - 0.25).abs() < 1e-12);
        // Past the end of the first line, the end itself is closest.
        let past = closest(
            [v(0., 0., 0.), v(1., 0., 0.)],
            [v(4., -1., 0.), v(4., 1., 0.)],
        );
        assert!((past.0 - 1.).abs() < 1e-12 && (past.1 - 0.5).abs() < 1e-12);
        let along = closest(
            [v(0., 0., 0.), v(1., 0., 0.)],
            [v(0., 1., 0.), v(1., 1., 0.)],
        );
        assert!((along.0 - along.1).abs() < 1e-12);
    }

    #[test]
    fn a_wide_link_gets_two_bars_and_a_round_one_gets_one() {
        let slab = |x: f64, y: f64| -> Vec<Vec3> {
            (0..2000)
                .map(|i| {
                    let a = f64::from(i) * 0.7;
                    Vec3::new(x * a.cos(), y * a.sin(), f64::from(i) / 2000.)
                })
                .collect()
        };
        let wide = bars(3, &slab(0.2, 0.1));
        assert_eq!(wide.len(), 2);
        for bar in &wide {
            assert!((bar.ends[0].0.x.abs() - 0.1).abs() < 0.01, "{bar:?}");
            assert!((bar.ends[1].1 - 0.1).abs() < 0.01, "{bar:?}");
        }
        assert_eq!(bars(0, &slab(0.1, 0.09)).len(), 1);
    }
}
