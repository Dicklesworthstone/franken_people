//! A sheet of skin for the body, and another for the head. The rest surface is cut into pieces that each lie nearly
//! flat, and the pieces are packed into a square. Colour and relief are painted from the place in
//! space that a texel covers, so both sides of a cut agree.
use super::micro::{byte, encode};
use crate::{
    Point, Result,
    math::{add, cross, length, mul, sub, unit},
};

/// Free texels around a piece. Painting runs on into them, so a blurred copy of the sheet does
/// not mix in what lies next to it.
const MARGIN: usize = 5;

/// What the skin adds at one place.
#[derive(Clone, Copy, Debug)]
pub(super) struct Mark {
    /// Share of the light that comes back, against even skin, in linear light.
    pub colour: Point,
    /// Height above the solid in millimetres.
    pub height: f64,
    /// Specular reflectance against that of skin on average, which is 1.
    pub gloss: f64,
}

/// The most gloss a relief image holds. Its alpha stores the share of this, and the materials of skin
/// raise their specular colour by it.
pub(super) const GLOSS_TOP: f64 = 1.2;

/// Light that a texel of even skin returns, in sRGB. It leaves room for paler marks.
pub(super) const EVEN: f64 = 236.5;
/// Places inside a texel where the skin is looked at: the middle, then four for fine detail.
const PLACES: [[f64; 2]; 5] = [
    [0.5, 0.5],
    [0.125, 0.375],
    [0.375, 0.875],
    [0.625, 0.125],
    [0.875, 0.625],
];
/// Neighbours that differ by no more than this many levels need no closer look.
const PLAIN: u8 = 2;

/// A piece is seen along one axis, then turned and moved into its place.
#[derive(Clone, Debug)]
struct Piece {
    axis: usize,
    turn: [f64; 2],
    /// Texels for a millimetre.
    scale: f64,
    /// Corner of its box, before and after packing.
    from: [f64; 2],
    to: [f64; 2],
}

fn flat(axis: usize, p: Point) -> [f64; 2] {
    [[p[1], p[2]], [p[0], p[2]], [p[0], p[1]]][axis]
}

impl Piece {
    fn at(&self, p: Point) -> [f64; 2] {
        let ([a, b], [c, s]) = (flat(self.axis, p), self.turn);
        [
            (c * a - s * b) * self.scale - self.from[0] + self.to[0],
            (s * a + c * b) * self.scale - self.from[1] + self.to[1],
        ]
    }
}

pub(super) struct Sheet {
    edge: usize,
    /// The piece of every triangle.
    piece: Vec<u32>,
    pieces: Vec<Piece>,
}

/// Neighbours of each triangle across its three edges.
fn neighbours(faces: &[[u32; 3]]) -> Vec<[u32; 3]> {
    let mut edges = Vec::with_capacity(faces.len() * 3);
    for (t, f) in faces.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (f[k], f[(k + 1) % 3]);
            edges.push((a.min(b), a.max(b), t as u32, k));
        }
    }
    edges.sort_unstable();
    let mut out = vec![[u32::MAX; 3]; faces.len()];
    for pair in edges.windows(2) {
        let ([a, b], [c, d]) = ([pair[0].0, pair[0].1], [pair[1].0, pair[1].1]);
        if a == c && b == d {
            out[pair[0].2 as usize][pair[0].3] = pair[1].2;
            out[pair[1].2 as usize][pair[1].3] = pair[0].2;
        }
    }
    out
}

/// Connected triangles that share a label, numbered in order of their first triangle.
fn components(label: &[u8], next: &[[u32; 3]]) -> (Vec<u32>, usize) {
    let mut id = vec![u32::MAX; label.len()];
    let mut count = 0;
    let mut open = Vec::new();
    for start in 0..label.len() {
        if id[start] != u32::MAX {
            continue;
        }
        id[start] = count;
        open.push(start);
        while let Some(t) = open.pop() {
            for &n in next[t].iter().filter(|&&n| n != u32::MAX) {
                let n = n as usize;
                if id[n] == u32::MAX && label[n] == label[t] {
                    id[n] = count;
                    open.push(n);
                }
            }
        }
        count += 1;
    }
    (id, count as usize)
}

/// Call `each` with the cells of a grid whose centres a triangle covers. `rim` adds those exactly
/// on its edges.
fn cells([a, b, c]: [[f64; 2]; 3], rim: bool, mut each: impl FnMut(usize, usize)) {
    let reach = |k: usize| {
        let (low, high) = (a[k].min(b[k]).min(c[k]), a[k].max(b[k]).max(c[k]));
        (low - 0.5).ceil() as usize..=(high - 0.5).floor().max(0.) as usize
    };
    let side = |p: [f64; 2], q: [f64; 2], x: f64, y: f64| {
        (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0])
    };
    let whole = side(a, b, c[0], c[1]);
    for y in reach(1) {
        for x in reach(0) {
            let (u, v) = (x as f64 + 0.5, y as f64 + 0.5);
            let inside = [side(a, b, u, v), side(b, c, u, v), side(c, a, u, v)];
            if inside
                .iter()
                .all(|s| s * whole > 0. || rim && s * whole == 0.)
            {
                each(x, y);
            }
        }
    }
}

/// Cut pieces that fold over themselves when they are laid flat, as the rim of an ear does.
/// `lay` flattens the corners of a triangle, in millimetres.
fn unfold(
    (piece, count): (Vec<u32>, usize),
    next: &[[u32; 3]],
    lay: impl Fn(usize) -> [[f64; 2]; 3],
) -> (Vec<u32>, usize) {
    const STEP: f64 = 0.3;
    let mut members = vec![Vec::new(); count];
    for (t, &c) in piece.iter().enumerate() {
        members[c as usize].push(t);
    }
    let mut out = vec![u32::MAX; piece.len()];
    let mut fresh = 0;
    for mut left in members {
        let mut low = [f64::MAX; 2];
        let mut high = [f64::MIN; 2];
        for p in left.iter().flat_map(|&t| lay(t)) {
            low = std::array::from_fn(|k| low[k].min(p[k]));
            high = std::array::from_fn(|k| high[k].max(p[k]));
        }
        let [wide, tall] = [0, 1].map(|k| ((high[k] - low[k]) / STEP) as usize + 2);
        while let Some(&start) = left.first() {
            // Grow outwards from one triangle and stop where the place is taken.
            let mut taken = vec![false; wide * tall];
            let mut seen = std::collections::BTreeSet::from([start]);
            let mut open = std::collections::VecDeque::from([start]);
            while let Some(t) = open.pop_front() {
                let flat = lay(t).map(|p| [0, 1].map(|k| (p[k] - low[k]) / STEP));
                let mut free = true;
                cells(flat, false, |x, y| free &= !taken[y * wide + x]);
                if !free {
                    continue;
                }
                cells(flat, false, |x, y| taken[y * wide + x] = true);
                out[t] = fresh;
                for &n in next[t].iter().filter(|&&n| n != u32::MAX) {
                    let n = n as usize;
                    if piece[n] == piece[t] && out[n] == u32::MAX && seen.insert(n) {
                        open.push_back(n);
                    }
                }
            }
            fresh += 1;
            left.retain(|&t| out[t] == u32::MAX);
        }
    }
    (out, fresh as usize)
}

/// Place boxes in a square from the bottom up, each where it lies lowest. None if they don't fit.
fn pack(sizes: &[[usize; 2]], edge: usize) -> Option<Vec<[usize; 2]>> {
    let mut order: Vec<_> = (0..sizes.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse((sizes[i][1], sizes[i][0], i)));
    // The upper outline of what is placed: where each step starts, and its height.
    let mut line = vec![[0, 0]];
    let mut out = vec![[0, 0]; sizes.len()];
    for i in order {
        let [w, h] = sizes[i];
        let end = |k: usize| line.get(k + 1).map_or(edge, |s: &[usize; 2]| s[0]);
        let mut best: Option<[usize; 2]> = None;
        for k in 0..line.len() {
            let x = line[k][0];
            if x + w > edge {
                break;
            }
            let top = (k..line.len()).take_while(|&j| line[j][0] < x + w);
            let y = top.map(|j| line[j][1]).max().unwrap_or(0);
            if y + h <= edge && best.is_none_or(|b| y < b[1]) {
                best = Some([x, y]);
            }
        }
        let [x, y] = best?;
        out[i] = [x, y];
        // Put the new step in and drop what it covers.
        let last = (0..line.len()).rev().find(|&k| line[k][0] < x + w)?;
        let rest = (end(last) > x + w).then_some([x + w, line[last][1]]);
        let mut fresh: Vec<_> = line.iter().filter(|s| s[0] < x).copied().collect();
        fresh.push([x, y + h]);
        fresh.extend(rest);
        fresh.extend(line.iter().filter(|s| s[0] >= x + w));
        line = fresh;
    }
    Some(out)
}

impl Sheet {
    /// Lay out a surface, in millimetres. `group` names the part of the body that a point
    /// belongs to, and pieces don't reach across parts. `fine` says how many texels a part gets for
    /// the same length, against the others.
    pub(super) fn new(
        points: &[Point],
        faces: &[[u32; 3]],
        group: impl Fn(u32) -> u8,
        fine: impl Fn(u8) -> f64,
        edge: usize,
    ) -> Self {
        let normal: Vec<Point> = faces
            .iter()
            .map(|f| {
                let [a, b, c] = f.map(|i| points[i as usize]);
                unit(cross(sub(b, a), sub(c, a)))
            })
            .collect();
        let part: Vec<u8> = faces
            .iter()
            .map(|f| f.iter().map(|&i| group(i)).max().unwrap_or(0))
            .collect();
        let next = neighbours(faces);
        // Six directions in each part. Then let the borders run straighter.
        let toward = |t: usize, l: u8| {
            let n = normal[t][usize::from(l % 6 / 2)];
            if l.is_multiple_of(2) { n } else { -n }
        };
        let mut label: Vec<u8> = (0..faces.len())
            .map(|t| {
                (0..6).map(|d| 6 * part[t] + d).fold(6 * part[t], |a, b| {
                    if toward(t, b) > toward(t, a) { b } else { a }
                })
            })
            .collect();
        for _ in 0..12 {
            for t in 0..faces.len() {
                let near = next[t].map(|n| label.get(n as usize).copied());
                let two = near[0].filter(|l| near[1] == Some(*l) || near[2] == Some(*l));
                let two = two.or(near[1].filter(|l| near[2] == Some(*l)));
                if let Some(l) = two.filter(|&l| l / 6 == part[t] && toward(t, l) > 0.35) {
                    label[t] = l;
                }
            }
        }
        // Give scraps to a neighbour that still sees them from outside.
        let mut found = components(&label, &next);
        for _ in 0..6 {
            let mut members = vec![Vec::new(); found.1];
            for (t, &c) in found.0.iter().enumerate() {
                members[c as usize].push(t);
            }
            for scrap in members.iter().filter(|m| m.len() < 400) {
                let own = label[scrap[0]];
                let mut border = std::collections::BTreeMap::new();
                for n in scrap.iter().flat_map(|&t| next[t]) {
                    if let Some(&l) = label.get(n as usize)
                        && l != own
                        && l / 6 == own / 6
                    {
                        *border.entry(l).or_insert(0) += 1;
                    }
                }
                let seen = |l: u8| scrap.iter().all(|&t| toward(t, l) > 0.2);
                let best = border.into_iter().filter(|b| seen(b.0)).max_by_key(|b| b.1);
                if let Some((l, _)) = best {
                    scrap.iter().for_each(|&t| label[t] = l);
                }
            }
            found = components(&label, &next);
        }
        let (piece, count) = unfold(found, &next, |t| {
            faces[t].map(|i| flat(usize::from(label[t] % 6 / 2), points[i as usize]))
        });
        let mut outline = vec![Vec::new(); count];
        let mut first = vec![usize::MAX; count];
        for (t, f) in faces.iter().enumerate() {
            let c = piece[t] as usize;
            first[c] = first[c].min(t);
            outline[c].extend(f.map(|i| flat(usize::from(label[t] % 6 / 2), points[i as usize])));
        }
        // Turn each piece so its box is small and stands upright.
        let mut pieces: Vec<(Piece, [f64; 2])> = (0..count)
            .map(|c| {
                let turned = |step: usize| {
                    let (s, c0) = (step as f64 * 3_f64.to_radians()).sin_cos();
                    let mut low = [f64::MAX; 2];
                    let mut high = [f64::MIN; 2];
                    for [a, b] in &outline[c] {
                        for (k, v) in [c0 * a - s * b, s * a + c0 * b].into_iter().enumerate() {
                            low[k] = low[k].min(v);
                            high[k] = high[k].max(v);
                        }
                    }
                    ([c0, s], low, [high[0] - low[0], high[1] - low[1]])
                };
                let area = |b: &([f64; 2], [f64; 2], [f64; 2])| b.2[0] * b.2[1];
                let (turn, from, size) = (0..60)
                    .map(turned)
                    .filter(|b| b.2[1] >= b.2[0])
                    .min_by(|a, b| area(a).total_cmp(&area(b)))
                    .unwrap_or_else(|| turned(0));
                let label = label[first[c]];
                let piece = Piece {
                    axis: usize::from(label % 6 / 2),
                    turn,
                    scale: fine(label / 6),
                    from,
                    to: [0.; 2],
                };
                (piece, size)
            })
            .collect();
        // The largest scale at which everything fits.
        let sizes = |scale: f64| -> Vec<[usize; 2]> {
            let cells = |(p, size): &(Piece, [f64; 2])| {
                size.map(|s| (s * p.scale * scale).ceil() as usize + 2 * MARGIN + 1)
            };
            pieces.iter().map(cells).collect()
        };
        let (mut low, mut high) = (0., edge as f64 / 200.);
        let mut places = Vec::new();
        for _ in 0..14 {
            let middle = (low + high) / 2.;
            match pack(&sizes(middle), edge) {
                Some(p) => (low, places) = (middle, p),
                None => high = middle,
            }
        }
        assert!(low > 0., "a skin sheet of {edge} texels is too small");
        for ((p, _), to) in pieces.iter_mut().zip(places) {
            p.scale *= low;
            p.from = p.from.map(|x| x * p.scale);
            p.to = to.map(|x| (x + MARGIN) as f64 + 0.5);
        }
        Self {
            edge,
            piece,
            pieces: pieces.into_iter().map(|p| p.0).collect(),
        }
    }

    /// The piece that a triangle lies in, and the axis it is seen along.
    pub(super) fn piece(&self, triangle: usize) -> (u32, usize) {
        let c = self.piece[triangle];
        (c, self.pieces[c as usize].axis)
    }

    /// Texture coordinates of a point on a piece.
    pub(super) fn uv(&self, piece: u32, p: Point) -> [f64; 2] {
        self.pieces[piece as usize]
            .at(p)
            .map(|x| x / self.edge as f64)
    }

    /// The triangle that covers each texel.
    fn cover(&self, points: &[Point], faces: &[[u32; 3]]) -> Vec<u32> {
        let n = self.edge;
        let mut owner = vec![u32::MAX; n * n];
        for (t, f) in faces.iter().enumerate() {
            let piece = &self.pieces[self.piece[t] as usize];
            cells(f.map(|i| piece.at(points[i as usize])), true, |x, y| {
                owner[y * n + x] = t as u32;
            });
        }
        owner
    }

    /// The triangle that covers each texel, or runs on into it from the edge of a piece.
    fn owners(&self, points: &[Point], faces: &[[u32; 3]]) -> Vec<u32> {
        let n = self.edge;
        let mut owner = self.cover(points, faces);
        for _ in 0..MARGIN {
            let before = owner.clone();
            for y in 1..n - 1 {
                for x in 1..n - 1 {
                    let i = y * n + x;
                    if before[i] == u32::MAX {
                        let near = [i - 1, i + 1, i - n, i + n];
                        owner[i] = near
                            .map(|j| before[j])
                            .into_iter()
                            .min()
                            .unwrap_or(u32::MAX);
                    }
                }
            }
        }
        owner
    }

    /// Texels that triangles cover together, and those left when each counts once. The two differ
    /// where one piece of skin lies on another.
    #[cfg(test)]
    pub(super) fn covered(&self, points: &[Point], faces: &[[u32; 3]]) -> [f64; 2] {
        let area = faces.iter().enumerate().map(|(t, f)| {
            let [a, b, c] = f.map(|i| self.uv(self.piece[t], points[i as usize]));
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.
        });
        let seen = self
            .cover(points, faces)
            .into_iter()
            .filter(|&t| t != u32::MAX)
            .count();
        [
            area.sum::<f64>() * (self.edge * self.edge) as f64,
            seen as f64,
        ]
    }

    /// Paint the sheet. `laid` holds the points that it was laid out with. `points` are the places
    /// that `mark` knows them by, with their normals, and `extra` holds three more values for each
    /// of them, or nothing. `mark` is asked for every texel with all three in between.
    /// Returns the colour and the relief as images. The alpha of the relief is the gloss.
    pub(super) fn paint(
        &self,
        laid: &[Point],
        points: &[Point],
        normals: &[Point],
        extra: &[Point],
        faces: &[[u32; 3]],
        mark: impl Fn(Point, Point, Point) -> Mark + Sync,
    ) -> Result<[Vec<u8>; 2]> {
        let n = self.edge;
        let owner = self.owners(laid, faces);
        // How place and normal change from texel to texel on one triangle.
        struct Plane {
            origin: [Point; 4],
            step: [[Point; 2]; 4],
        }
        let plane = |t: u32| {
            let f = faces[t as usize].map(|i| i as usize);
            let [a, b, c] = f.map(|i| self.pieces[self.piece[t as usize] as usize].at(laid[i]));
            let (e, g) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
            let area = e[0] * g[1] - e[1] * g[0];
            let area = if area.abs() < 1e-9 { 1e-9 } else { area };
            let fit = |v: [Point; 3]| {
                let (p, q) = (sub(v[1], v[0]), sub(v[2], v[0]));
                let du = mul(sub(mul(p, g[1]), mul(q, e[1])), 1. / area);
                let dv = mul(sub(mul(q, e[0]), mul(p, g[0])), 1. / area);
                let zero = sub(v[0], add(mul(du, a[0]), mul(dv, a[1])));
                (zero, [du, dv])
            };
            let more = |i: usize| extra.get(i).copied().unwrap_or_default();
            let all = [
                f.map(|i| points[i]),
                f.map(|i| normals[i]),
                f.map(more),
                f.map(|i| laid[i]),
            ]
            .map(fit);
            Plane {
                origin: all.map(|v| v.0),
                step: all.map(|v| v.1),
            }
        };
        let even = super::pigment::linear([EVEN; 3])[0];
        // The mean of some places inside one texel: height, colour as it is stored, then gloss.
        let sample = |on: &Plane, x: usize, y: usize, places: &[[f64; 2]]| {
            let (mut height, mut tint, mut gloss) = (0., [0.; 3], 0.);
            for [u, v] in places {
                let (u, v) = (x as f64 + u, y as f64 + v);
                let at = |k: usize| {
                    let [du, dv] = on.step[k];
                    add(on.origin[k], add(mul(du, u), mul(dv, v)))
                };
                let m = mark(at(0), unit(at(1)), at(2));
                height += m.height;
                tint = add(tint, m.colour);
                gloss += m.gloss;
            }
            let share = 1. / places.len() as f64;
            let tint = tint.map(|c| byte(srgb(even * share * c)));
            (
                (share * height) as f32,
                tint,
                byte(255. * share * gloss / GLOSS_TOP),
            )
        };
        let mut height = vec![0_f32; n * n];
        let mut colour = vec![byte(EVEN); 3 * n * n];
        let mut gloss = vec![byte(255. / GLOSS_TOP); n * n];
        // Hairs and pores are finer than a texel. Where neighbours differ, take more places in a second round.
        for places in [&PLACES[..1], &PLACES[1..]] {
            let first = if places.len() > 1 {
                colour.clone()
            } else {
                Vec::new()
            };
            let plain = |x: usize, y: usize| {
                let level = |x: usize, y: usize| &first[3 * (y * n + x)..][..3];
                let here = level(x, y);
                (y.saturating_sub(1)..(y + 2).min(n)).all(|j| {
                    (x.saturating_sub(1)..(x + 2).min(n))
                        .all(|i| (0..3).all(|k| level(i, j)[k].abs_diff(here[k]) <= PLAIN))
                })
            };
            rows(
                height
                    .chunks_mut(n)
                    .zip(colour.chunks_mut(3 * n))
                    .zip(gloss.chunks_mut(n)),
                |y, ((h, c), g)| {
                    let mut last = (u32::MAX, None);
                    for x in 0..n {
                        let t = owner[y * n + x];
                        if t == u32::MAX || !first.is_empty() && plain(x, y) {
                            continue;
                        }
                        if last.0 != t {
                            last = (t, Some(plane(t)));
                        }
                        let Some(on) = &last.1 else { continue };
                        let tint;
                        (h[x], tint, g[x]) = sample(on, x, y, places);
                        c[3 * x..3 * x + 3].copy_from_slice(&tint);
                    }
                },
            );
        }
        let mut relief = vec![0; 4 * n * n];
        rows(relief.chunks_mut(4 * n).zip(0..), |y, (row, _)| {
            for x in 0..n {
                let t = owner[y * n + x];
                let slope = if t == u32::MAX {
                    [0.; 2]
                } else {
                    let step = plane(t).step[3];
                    // Neighbours that hold no skin have no height to compare with.
                    let rise = |low: Option<usize>, high: usize, mm: f64| {
                        let here = f64::from(height[y * n + x]);
                        let known = |i: Option<usize>| {
                            i.filter(|&i| owner.get(i).is_some_and(|&o| o != u32::MAX))
                        };
                        let (a, b) = (known(low), known(Some(high)));
                        let span = f64::from(u8::from(a.is_some()) + u8::from(b.is_some()));
                        let value = |i: Option<usize>| i.map_or(here, |i| f64::from(height[i]));
                        if span == 0. {
                            0.
                        } else {
                            (value(b) - value(a)) / (span * mm.max(1e-6))
                        }
                    };
                    let i = y * n + x;
                    [
                        rise(i.checked_sub(1), i + 1, length(step[0])),
                        rise(i.checked_sub(n), i + n, length(step[1])),
                    ]
                };
                // Green points up the image, and rows count down.
                let out = unit([-slope[0], slope[1], 1.]);
                for k in 0..3 {
                    row[4 * x + k] = byte(127.5 + 127.5 * out[k]);
                }
                row[4 * x + 3] = gloss[y * n + x];
            }
        });
        Ok([encode(n, colour)?, encode(n, relief)?])
    }
}

pub(super) fn srgb(c: f64) -> f64 {
    let c = c.clamp(0., 1.);
    255. * if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1. / 2.4) - 0.055
    }
}

/// Run a task for every row, on as many threads as the machine offers.
fn rows<T: Send>(rows: impl Iterator<Item = T>, task: impl Fn(usize, T) + Sync) {
    let mut list: Vec<_> = rows.enumerate().collect();
    let threads = if cfg!(target_arch = "wasm32") {
        1
    } else {
        std::thread::available_parallelism().map_or(1, |n| n.get().min(16))
    };
    if threads == 1 {
        return list.into_iter().for_each(|(y, row)| task(y, row));
    }
    // Deal the rows out in turn, because skin covers some parts of the sheet more than others.
    let mut hands: Vec<Vec<_>> = (0..threads).map(|_| Vec::new()).collect();
    for (k, row) in list.drain(..).enumerate() {
        hands[k % threads].push(row);
    }
    std::thread::scope(|s| {
        for hand in hands {
            s.spawn(|| hand.into_iter().for_each(|(y, row)| task(y, row)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{dot, normals};

    /// A box with a grid on every side, and the triangles that close it.
    fn block() -> (Vec<Point>, Vec<[u32; 3]>) {
        const N: usize = 12;
        let mut points: Vec<Point> = Vec::new();
        let mut faces = Vec::new();
        for axis in 0..3 {
            for end in [0., 1.] {
                let mut id = |i: usize, j: usize| {
                    let mut p = [0.; 3];
                    p[axis] = 60. * end;
                    p[(axis + 1) % 3] = 60. * i as f64 / N as f64;
                    p[(axis + 2) % 3] = 60. * j as f64 / N as f64;
                    points.iter().position(|q| *q == p).unwrap_or_else(|| {
                        points.push(p);
                        points.len() - 1
                    }) as u32
                };
                for i in 0..N {
                    for j in 0..N {
                        let q = [id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)];
                        let [a, b, c, d] = if end == 1. {
                            q
                        } else {
                            [q[3], q[2], q[1], q[0]]
                        };
                        faces.extend([[a, b, c], [a, c, d]]);
                    }
                }
            }
        }
        (points, faces)
    }

    /// Width, the values and the number of channels.
    fn pixels(image: &[u8]) -> (usize, Vec<f64>, usize) {
        let mut reader = png::Decoder::new(std::io::Cursor::new(image))
            .read_info()
            .unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut data).unwrap();
        (
            info.width as usize,
            data.into_iter().map(f64::from).collect(),
            info.color_type.samples(),
        )
    }

    /// What a viewer reads from an image at texture coordinates.
    fn read(image: &(usize, Vec<f64>, usize), uv: [f64; 2]) -> Point {
        let [r, g, b, _] = read_all(image, uv);
        [r, g, b]
    }

    /// The same with the alpha, which is zero where the image has none.
    fn read_all((n, data, step): &(usize, Vec<f64>, usize), uv: [f64; 2]) -> [f64; 4] {
        let [x, y] = uv.map(|t| t * *n as f64 - 0.5);
        let (i, j) = (x.floor() as usize, y.floor() as usize);
        let (a, b) = (x - x.floor(), y - y.floor());
        std::array::from_fn(|k| {
            if k >= *step {
                return 0.;
            }
            let at = |i: usize, j: usize| data[step * (j * n + i) + k];
            (1. - b) * ((1. - a) * at(i, j) + a * at(i + 1, j))
                + b * ((1. - a) * at(i, j + 1) + a * at(i + 1, j + 1))
        })
    }

    #[test]
    fn both_sides_of_a_cut_show_what_lies_there() {
        let (points, faces) = block();
        let sheet = Sheet::new(&points, &faces, |_| 0, |_| 1., 256);
        let colour = |p: Point| p.map(|x| 0.3 + 0.6 * x / 60.);
        let shine = |p: Point| 0.9 + 0.25 * p[0] / 60.;
        let mark = |p: Point, _| Mark {
            colour: colour(p),
            height: 0.2 * p[2],
            gloss: shine(p),
        };
        let out = normals(&points, &faces);
        let images = sheet
            .paint(&points, &points, &out, &[], &faces, |p, n, _| mark(p, n))
            .unwrap();
        let [flat, relief] = images.map(|i| pixels(&i));
        let even = crate::portrait::pigment::linear([EVEN; 3])[0];
        for (t, f) in faces.iter().enumerate() {
            let [a, b, c] = f.map(|i| points[i as usize]);
            let (piece, _) = sheet.piece(t);
            for p in [a, b, c] {
                let seen = read(&flat, sheet.uv(piece, p));
                for (s, c) in seen.into_iter().zip(colour(p)) {
                    // Half a texel is worth one step of 255 here.
                    assert!((s - srgb(even * c)).abs() < 2.5, "{p:?} {s}");
                }
            }
            // Turn the relief back into space the way a viewer does. A surface that rises
            // upward leans its normal down.
            let n = unit(cross(sub(b, a), sub(c, a)));
            if n[2].abs() > 0.5 {
                continue;
            }
            let uv = [a, b, c].map(|p| sheet.uv(piece, p));
            let (e, g) = (sub(b, a), sub(c, a));
            let (s, v) = (
                [uv[1][0] - uv[0][0], uv[1][1] - uv[0][1]],
                [uv[2][0] - uv[0][0], uv[2][1] - uv[0][1]],
            );
            let det = s[0] * v[1] - s[1] * v[0];
            let along = unit(mul(sub(mul(e, v[1]), mul(g, s[1])), 1. / det));
            let up = unit(mul(sub(mul(g, s[0]), mul(e, v[0])), -1. / det));
            let middle = std::array::from_fn(|k| (uv[0][k] + uv[1][k] + uv[2][k]) / 3.);
            let [x, y, z] = read(&relief, middle).map(|c| c / 127.5 - 1.);
            let seen = unit(add(add(mul(along, x), mul(up, y)), mul(n, z)));
            let expected = unit(sub(n, [0., 0., 0.2]));
            assert!(dot(seen, expected) > 0.9995, "{n:?} {seen:?}");
            let gloss = read_all(&relief, middle)[3] / 255. * GLOSS_TOP;
            let place: Point = std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.);
            assert!((gloss - shine(place)).abs() < 0.01, "{place:?} {gloss}");
        }
    }

    /// If two pieces of skin lay on each other, both would show the same colour.
    #[test]
    fn boxes_keep_apart_and_stay_on_the_sheet() {
        let sizes: Vec<_> = (0..80).map(|i| [3 + 7 * i % 41, 5 + 11 * i % 53]).collect();
        let places = pack(&sizes, 300).unwrap();
        for (i, (p, s)) in places.iter().zip(&sizes).enumerate() {
            assert!(p[0] + s[0] <= 300 && p[1] + s[1] <= 300);
            for (q, t) in places.iter().zip(&sizes).take(i) {
                assert!(
                    (0..2).any(|k| p[k] + s[k] <= q[k] || q[k] + t[k] <= p[k]),
                    "{p:?} {q:?}"
                );
            }
        }
        assert!(pack(&sizes, 120).is_none());
    }
}
