//! Keep the strip between two stations clear of the fitted pinna.
//! Work in fitted millimetres and keep the follicle on the original triangle.
use super::{
    Dice, Guard, HashMap, Lay, Part, Point, Shell, add, cross, dist, dot, length, mix, mul, smooth,
    sub, unit,
};
use crate::collider::closest;

/// A ribbon between two stations lies in the capsule swept out by
/// its centre and the larger half-width, even when the ribbon twists.
fn near(a: Point, b: Point, t: [Point; 3], radius: f64) -> bool {
    let axis = sub(b, a);
    let dir = unit(axis);
    // Project along the line. The closest point on the projected
    // triangle gives a closest pair on the infinite line. Outside the
    // segment the constrained minimum is at the corresponding end.
    let relative = t.map(|p| sub(p, a));
    let height = relative.map(|v| dot(v, dir));
    let flat = relative.map(|v| sub(v, mul(dir, dot(v, dir))));
    let (point, weights) = closest([0.; 3], flat);
    if dot(point, point) >= radius * radius {
        return false;
    }
    let h = dot(weights, height);
    if h < 0. {
        dist(closest(a, t).0, a) < radius
    } else if h > length(axis) {
        dist(closest(b, t).0, b) < radius
    } else {
        true
    }
}

struct Patch {
    low: Point,
    high: Point,
    face: [Point; 3],
}

impl Patch {
    fn new(face: [Point; 3]) -> Self {
        let [a, b, c] = face;
        Self {
            low: std::array::from_fn(|i| a[i].min(b[i]).min(c[i])),
            high: std::array::from_fn(|i| a[i].max(b[i]).max(c[i])),
            face,
        }
    }
    fn overlaps(&self, low: Point, high: Point) -> bool {
        (0..3).all(|i| self.low[i] <= high[i] && self.high[i] >= low[i])
    }
}

fn cells(low: Point, high: Point) -> impl Iterator<Item = [i64; 3]> {
    let [i, j, k] = Guard::cell(low);
    let [x, y, z] = Guard::cell(high);
    (i..=x).flat_map(move |a| (j..=y).flat_map(move |b| (k..=z).map(move |c| [a, b, c])))
}

fn alignment(rows: &[Point]) -> f64 {
    rows.windows(3)
        .map(|s| dot(unit(sub(s[1], s[0])), unit(sub(s[2], s[1]))))
        .fold(1., f64::min)
}

/// Turn a short strand down the temple when its path to the tie is
/// obstructed. The slope, bow and length belong to this follicle. Try
/// both arcs before asking the original short routes for more clearance.
fn temple_wisp(
    trial: &mut [Point],
    normal: Point,
    mut dice: Dice,
    scalp: &Shell,
    clear: impl Fn(&[Point]) -> bool,
) -> bool {
    let across = unit(cross([0., 0., 1.], normal));
    let down = cross(across, normal);
    let back = mul(across, normal[0].signum());
    let reach = dice.between(5.5, 11.);
    let lean = dice.between(-0.5, 0.2);
    let bow = dice.between(0.08, 0.16);
    let lift = dice.between(0.7, 1.5);
    let first = trial[0];
    let last = trial.len() - 1;
    for tilt in [lean, lean - 0.65, lean + 0.65] {
        let (sin, cos) = tilt.sin_cos();
        let along = add(mul(down, cos), mul(back, sin));
        let side = sub(mul(back, cos), mul(down, sin));
        for bend in [bow, -bow] {
            for (k, p) in trial.iter_mut().enumerate().skip(1) {
                let s = k as f64 / last as f64;
                let sweep = add(mul(along, s), mul(side, bend * 4. * s * (1. - s)));
                let rise = lift * smooth(s, 0., 0.5);
                let offset = add(mul(sweep, reach), mul(normal, rise));
                *p = scalp.lift(add(first, mul(offset, scalp.scale)), 0.4 * scalp.scale);
            }
            if clear(trial) {
                return true;
            }
        }
    }
    false
}

/// A root against the rim may need to leave the scalp at a steep angle.
/// Keep the exit direction but shorten that step, then recover the original
/// spacing over four rows. Keep the old route if the rounded one snags.
fn round_entry(route: &mut [Point], scalp: &Shell, clear: impl Fn(&[Point]) -> bool) {
    if route.len() < 6 {
        return;
    }
    // Row four also affects the bend at row five, when there is one.
    let end = route.len().min(7);
    let before = alignment(&route[..end]);
    if alignment(&route[..3]) > before {
        return;
    }
    let saved = [route[1], route[2], route[3], route[4]];
    for i in (1..=4).rev() {
        let step = 0.5 + (i - 1) as f64 / 8.;
        let p = mix(route[i - 1], route[i], step);
        route[i] = scalp.lift(p, 0.4 * scalp.scale);
    }
    if alignment(&route[..end]) <= before || !clear(route) {
        route[1..5].copy_from_slice(&saved);
    }
}

/// Last station held by the ear and last station that could swing back
/// against it. Outside the tuck a lock can still move, even close to the rim.
#[derive(Debug, PartialEq)]
pub(super) struct Support {
    tucked: usize,
    sheltered: usize,
}

impl Support {
    const START: f64 = 4.;
    const END: f64 = 45.;

    /// The guide follows the weight of the whole lock beyond the tuck.
    /// Give a strand within reach of the rim one fifth of that motion,
    /// then bring it back up to the full swing over the same length.
    /// Positions are fractions of a guide step, which is in rest mm.
    fn motion(&self, positions: &[f64], step: f64, k: usize) -> (f64, f64) {
        let release = |start: usize| {
            smooth(
                (positions[k] - positions[start]) * step,
                Self::START,
                Self::END,
            )
        };
        let guide = release(self.tucked);
        let clear = release(self.sheltered);
        (guide, clear + 0.2 * (guide - clear))
    }

    /// The guide sets the hinge shared by the lock. The strand can
    /// double back, bringing two rows much closer than the guide
    /// spacing. Bound their change in swing by the steepest slope of
    /// the same smooth release, measured along the fitted strand.
    pub(super) fn swing(
        &self,
        points: &[Point],
        positions: &[f64],
        step: f64,
        scale: f64,
    ) -> impl Iterator<Item = (f64, f64)> {
        assert_eq!(points.len(), positions.len());
        let step_mm = step / scale;
        let motion = move |k| self.motion(positions, step_mm, k);
        // Short strands can end while still partly tucked in.
        let reach = motion(points.len() - 1).0;
        let slope = 1.5 / ((Self::END - Self::START) * scale);
        let mut released = 0.;
        points.iter().enumerate().map(move |(k, &p)| {
            let (guide, free) = motion(k);
            let length = dist(points[k.saturating_sub(1)], p);
            released = free.min(released + slope * length);
            (guide, reach * released)
        })
    }
}

#[derive(Default)]
pub(super) struct Pinnae {
    bounds: [Option<(Point, Point)>; 2],
    cells: HashMap<[i64; 3], Vec<usize>>,
    faces: Vec<Patch>,
}

impl Pinnae {
    pub(super) fn new(face: &Part, skin: &[Point]) -> Self {
        let mut ears = Self::default();
        for tri in &face.faces[face.sections[0].triangles..] {
            ears.insert(tri.map(|i| skin[i as usize]));
        }
        ears
    }

    fn insert(&mut self, t: [Point; 3]) {
        let patch = Patch::new(t);
        // Search each ear's extent separately. Include the whole triangle
        // regardless of which side its first vertex falls on.
        let side = usize::from(t[0][0] < 0.);
        let (lo, hi) = self.bounds[side].get_or_insert((patch.low, patch.high));
        for i in 0..3 {
            lo[i] = lo[i].min(patch.low[i]);
            hi[i] = hi[i].max(patch.high[i]);
        }
        for cell in cells(patch.low, patch.high) {
            self.cells.entry(cell).or_default().push(self.faces.len());
        }
        self.faces.push(patch);
    }

    pub(super) fn blocked(&self, a: Point, b: Point, radius: f64) -> bool {
        let low = std::array::from_fn(|i| a[i].min(b[i]) - radius);
        let high = std::array::from_fn(|i| a[i].max(b[i]) + radius);
        self.bounds.iter().flatten().any(|(lo, hi)| {
            if (0..3).any(|i| low[i] > hi[i] || high[i] < lo[i]) {
                return false;
            }
            let from = std::array::from_fn(|i| low[i].max(lo[i]));
            let to = std::array::from_fn(|i| high[i].min(hi[i]));
            cells(from, to).any(|cell| {
                self.cells.get(&cell).is_some_and(|ids| {
                    ids.iter().any(|&i| {
                        let patch = &self.faces[i];
                        patch.overlaps(low, high) && near(a, b, patch.face, radius)
                    })
                })
            })
        })
    }

    /// The skull carries a tucked lock through its last brush with the rim.
    /// Farther below the hinge the tip sweeps a longer arc on a turn.
    /// Allow 3 mm sideways per 10 mm of drop at the lower end. This
    /// estimates support at bind. Check the actual motion separately.
    pub(super) fn support(&self, path: &[Point], scale: f64, hinge_z: f64) -> Support {
        const TUCK_MM: f64 = 4.;
        let radius = TUCK_MM * scale;
        let sheltered = path
            .windows(2)
            .rposition(|s| {
                let drop = hinge_z - s[0][2].min(s[1][2]);
                self.blocked(s[0], s[1], radius.max(0.3 * drop))
            })
            .map_or(0, |i| i + 1);
        let tucked = path
            .windows(2)
            .take(sheltered)
            .rposition(|s| self.blocked(s[0], s[1], radius))
            .map_or(0, |i| i + 1);
        Support { tucked, sheltered }
    }

    pub(super) fn comb(
        &self,
        path: &mut [Point],
        normal: Point,
        lay: Lay,
        wisp: Option<Dice>,
        scalp: &Shell,
        guard: &Guard,
    ) {
        let scale = scalp.scale;
        let margin = 0.05 * scale;
        let half = 0.5 * lay.width * scale;
        // Prefer room for the nominal width. If that much room is
        // unavailable at the fixed follicle, every route would fail
        // before its first step. A tapered ribbon is widest at its root.
        // Use its emitted half-width for the entire route in this case,
        // with the same extra margin around both edges.
        let radius = if lay.profile.root() < 1.
            && path
                .first()
                .is_some_and(|&p| self.blocked(p, p, half + margin))
        {
            half * lay.profile.root() + margin
        } else {
            half + margin
        };
        let blocked = |s: &[Point]| self.blocked(s[0], s[1], radius);
        let Some(first) = path.windows(2).position(blocked) else {
            return;
        };
        // Reject a bend that turns back on itself. A tight curl can
        // already have such a turn, in which case do not sharpen it.
        let limit = alignment(path).min(0.);
        // A slide into the open base of the ear can leave a whole segment
        // on the wrong side without ever straddling a triangle.
        let clear = |trial: &[Point]| {
            alignment(trial) >= limit
                && !trial.windows(2).any(blocked)
                && trial[1..]
                    .iter()
                    .all(|&p| guard.over(p).is_none_or(|(h, _)| h >= -0.4 * scale))
        };
        // Distribute the bend over neighbouring rows. Try the outside
        // and top of the rim, then comb forwards or back along the scalp.
        let side = path[first][0].signum();
        let centre = path[first + 1];
        let mut trial = path.to_vec();
        let weight: Vec<_> = path
            .iter()
            .map(|&p| smooth(dist(p, centre) / scale, 40., 0.))
            .collect();
        for mm in [0.5, 1., 2., 3., 5., 8., 12., 16.] {
            for dir in [
                [side, 0., 0.4],
                [0., 0., 1.],
                [0., -1., 0.],
                [0., 1., 0.],
                [side, 0., -0.4],
                [0., -0.6, 0.8],
                [0., 0.6, 0.8],
                [-side, 0., 0.],
                [side, 0., 2.],
                [side, 0.5, 1.],
            ] {
                let shift = mul(unit(dir), mm * scale);
                for k in 1..path.len() {
                    if weight[k] > 0. {
                        let p = add(path[k], mul(shift, weight[k]));
                        trial[k] = scalp.lift(p, 0.4 * scale);
                    }
                }
                if clear(&trial) {
                    round_entry(&mut trial, scalp, clear);
                    path.copy_from_slice(&trial);
                    return;
                }
            }
        }
        // A root tucked right into the fold may need to start along the
        // scalp before it can join the lock. Sweep back or forward first.
        for sign in [1., -1.] {
            let tangent = unit([0.12 * side, sign, 1.]);
            let step = sub(path[1], path[0]);
            let shift = sub(mul(tangent, length(step)), step);
            for k in 1..path.len() {
                trial[k] = scalp.lift(add(path[k], mul(shift, weight[k])), 0.4 * scale);
            }
            if clear(&trial) {
                round_entry(&mut trial, scalp, clear);
                path.copy_from_slice(&trial);
                return;
            }
        }
        // Leave a short temple wisp where a full-length lock would
        // have to double back over the rim. Keep the same root and
        // the same number of rows so its binding and taper are intact.
        if wisp.is_some_and(|dice| temple_wisp(&mut trial, normal, dice, scalp, clear)) {
            path.copy_from_slice(&trial);
            return;
        }
        let across = unit(cross([0., 0., 1.], normal));
        let up = cross(normal, across);
        let last = trial.len() - 1;
        // A tightly sampled root can lift into the fold before it has
        // travelled far enough along it. Try the same short wisp with
        // more of its length in the first step, leaving the tip fixed.
        for (mm, advance) in [false, true]
            .into_iter()
            .flat_map(|early| [12., 9., 6., 3.].map(|length| (length, early)))
        {
            for dir in [
                across,
                mul(across, -1.),
                up,
                mul(up, -1.),
                unit(add(up, across)),
                unit(sub(up, across)),
            ] {
                for (k, p) in trial.iter_mut().enumerate().skip(1) {
                    let s = k as f64 / last as f64;
                    let rise = 1.1 * smooth(s, 0., 0.5);
                    let run = mm * if advance { s.sqrt() } else { s };
                    let offset = add(mul(dir, run), mul(normal, rise));
                    *p = scalp.lift(add(path[0], mul(offset, scale)), 0.4 * scale);
                }
                if clear(&trial) {
                    path.copy_from_slice(&trial);
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearance_includes_the_strip_between_stations() {
        let t = [[-1., -1., 0.], [1., -1., 0.], [0., 1., 0.]];
        let a = [0., 0., -5.];
        let b = [0., 0., 5.];
        assert!(near(a, b, t, 0.2));
        assert!(!near(a, [0., 0., -0.3], t, 0.2));
        assert!(!near(b, [0., 0., 0.3], t, 0.2));
        // Centre clears the rim, the edge does not.
        assert!(near([0., 1.1, -3.], [0., 1.1, 3.], t, 0.2));
        assert!(!near([0., 1.3, -3.], [0., 1.3, 3.], t, 0.2));
        assert!(near([-2., 0., 0.1], [2., 0., 0.1], t, 0.2));
        assert!(!near([-2., 0., 0.3], [2., 0., 0.3], t, 0.2));
    }

    #[test]
    fn a_sharp_exit_rounds_only_when_the_whole_strip_stays_clear() {
        let scalp = Shell::new([0.; 3], 1., &[]);
        let ys = [0., -6., 2., 12., 18., 25., 30.];
        let original: [Point; 7] = std::array::from_fn(|i| [70., ys[i], 30. - 12. * i as f64]);
        let rim = [[69., -3., 18.], [71., -3., 18.], [70., -1., 18.]];
        let clear = |s: &[Point]| s.windows(2).all(|p| !near(p[0], p[1], rim, 0.2));
        assert!(clear(&original));
        let mut path = original;
        round_entry(&mut path, &scalp, clear);
        assert_eq!(path, original);
        round_entry(&mut path, &scalp, |_| true);
        assert!(!clear(&path));
        assert_eq!(path[0], original[0]);
        assert_eq!(&path[5..], &original[5..]);
        assert_eq!(path[1], mix(original[0], original[1], 0.5));
        assert!(alignment(&path) > alignment(&original));
    }

    #[test]
    fn a_lock_can_swing_into_the_rim_even_when_both_stations_clear_it() {
        let t = [[69., -1., 0.], [71., -1., 0.], [70., 1., 0.]];
        let mut ears = Pinnae::default();
        ears.insert(t);
        let path = [12., 5., -5., -13.].map(|z| [70., 3.4, z]);
        // The middle passes 2.4 mm from the rim. A 2.6 mm swing can
        // carry it through the ear while both ends remain well clear.
        assert!(!ears.blocked(path[1], path[2], 0.25));
        let swung = path.map(|p| sub(p, [0., 2.6, 0.]));
        assert!(ears.blocked(swung[1], swung[2], 0.25));
        assert_eq!(
            ears.support(&path, 1., 0.),
            Support {
                tucked: 2,
                sheltered: 2
            }
        );
        assert_eq!(
            ears.support(&path, 0.5, 0.),
            Support {
                tucked: 0,
                sheltered: 0
            }
        );
        // Same clearance, different leverage below the two hinges.
        let loose = path.map(|p| add(p, [0., 4., 0.]));
        assert_eq!(
            ears.support(&loose, 1., 0.),
            Support {
                tucked: 0,
                sheltered: 0
            }
        );
        assert_eq!(
            ears.support(&loose, 1., 25.),
            Support {
                tucked: 0,
                sheltered: 3
            }
        );
    }

    #[test]
    fn a_wave_releases_slowly_where_the_rows_come_close() {
        let support = Support {
            tucked: 0,
            sheltered: 0,
        };
        let rows = [0., 1., 2., 3., 4., 5.];
        for scale in [0.75, 1., 1.25] {
            // Ten rest mm of guide travel brings the strand only
            // half a rest mm back towards the preceding row.
            let wave = [0., 10., 20., 19.5, 40., 50.].map(|z| [0., 0., scale * z]);
            let swing: Vec<_> = support.swing(&wave, &rows, 10. * scale, scale).collect();
            assert_eq!(swing[0], (0., 0.));
            assert_eq!(swing[5], (1., 1.));
            assert!(swing[3].0 - swing[2].0 > 0.3);
            assert!((swing[3].1 - swing[2].1 - 1.5 * 0.5 / 41.).abs() < 1e-12);
            for (i, &(guide, free)) in swing.iter().enumerate() {
                assert_eq!(guide, support.motion(&rows, 10., i).0);
                assert!(free <= guide);
            }
            let short: Vec<_> = support
                .swing(&wave[..4], &rows[..4], 10. * scale, scale)
                .collect();
            for (i, &(guide, free)) in short.iter().enumerate() {
                assert_eq!(guide, swing[i].0);
                assert_eq!(free, short[3].0 * swing[i].1);
            }
        }
    }

    #[test]
    fn the_tuck_stays_put_but_a_neighbouring_lock_only_slows() {
        let rows = [0., 1., 1.25, 3., 4., 5., 7.];
        let near = Support {
            tucked: 1,
            sheltered: 4,
        };
        let free = Support {
            tucked: 1,
            sheltered: 1,
        };
        let swing: Vec<_> = (0..rows.len())
            .map(|k| near.motion(&rows, 15., k))
            .collect();
        assert_eq!(swing[..3], [(0., 0.); 3]);
        assert_eq!(swing[4], (1., 0.2));
        assert_eq!(swing[6], (1., 1.));
        assert!(swing[2..].windows(2).all(|p| p[0].1 < p[1].1));
        for (k, &(guide, limited)) in swing.iter().enumerate() {
            assert_eq!(free.motion(&rows, 15., k), (guide, guide));
            assert!(limited <= guide);
        }
    }

    #[test]
    fn a_fine_root_can_leave_a_fold_that_will_not_fit_the_nominal_width() {
        let t = [[70.4, -1., -1.], [70.4, 1., -1.], [70.4, 0., 1.]];
        let mut ears = Pinnae::default();
        ears.insert(t);
        let normal = [1., 0., 0.];
        let guard = Guard::new(t.into_iter().map(|p| (p, normal)));
        let scalp = Shell::new([0.; 3], 1., &[]);
        let root = [70., 0., 0.];
        let mut path = [root, [72., 0., 0.], [74., 0., 0.]];
        let width = 0.84;
        let nominal = width * 0.5 + 0.05;
        let emitted = width * 0.25 + 0.05;
        assert!(ears.blocked(root, root, nominal));
        assert!(!ears.blocked(root, root, emitted));
        assert!(ears.blocked(root, path[1], emitted));
        let lay = Lay {
            profile: super::super::WidthProfile::Fine,
            ..Lay::flat(width, 1.)
        };
        ears.comb(&mut path, normal, lay, None, &scalp, &guard);
        assert_eq!(path[0], root);
        assert!(path.windows(2).all(|s| !ears.blocked(s[0], s[1], emitted)));
    }

    #[test]
    fn loose_temple_hairs_fall_in_different_arcs_on_both_sides() {
        let scalp = Shell::new([0.; 3], 1., &[]);
        let fall = |side: f64, seed: u64| {
            let root = [70. * side, 0., 0.];
            let mut path = [root; 11];
            assert!(temple_wisp(
                &mut path,
                [side, 0., 0.],
                Dice::new(seed),
                &scalp,
                |_| true
            ));
            assert_eq!(path[0], root);
            assert!(path[10][2] < -4.);
            assert!(dist(path[5], mix(root, path[10], 0.5)) > 0.4);
            assert!(alignment(&path) > 0.);
            path
        };
        let a = fall(1., 42);
        assert_eq!(a, fall(1., 42));
        assert_ne!(a[10], fall(1., 43)[10]);
        assert_eq!(a.map(|[x, y, z]| [-x, y, z]), fall(-1., 42));
    }

    #[test]
    fn a_temple_arc_must_clear_the_whole_path() {
        let scalp = Shell::new([0.; 3], 1., &[]);
        let root = [70., 0., 0.];
        let mut path = [root; 11];
        let normal = [1., 0., 0.];
        let mut first = path;
        assert!(temple_wisp(
            &mut first,
            normal,
            Dice::new(17),
            &scalp,
            |_| true
        ));
        let open = |p: &[Point]| dist(p[5], first[5]) > 0.5;
        assert!(temple_wisp(&mut path, normal, Dice::new(17), &scalp, open));
        assert!(open(&path));
        assert_eq!(path[10], first[10]);
        assert!(!temple_wisp(
            &mut path,
            normal,
            Dice::new(17),
            &scalp,
            |_| false
        ));
        assert_eq!(path[0], root);
    }

    #[test]
    fn comb_routes_a_crossing_without_moving_the_root() {
        let t = [[69., -1., 0.], [71., -1., 0.], [70., 1., 0.]];
        let mut ears = Pinnae::default();
        ears.insert(t);
        let guard = Guard::new(t.into_iter().map(|p| (p, [0., 0., 1.])));
        let scalp = Shell::new([0.; 3], 1., &[]);
        let root = [70., 0., 6.];
        let mut path = [root, [70., 0., -6.], [70., 0., -18.]];
        assert!(ears.blocked(path[0], path[1], 0.25));
        assert_eq!(ears.support(&path, 1., 0.).tucked, 1);
        assert_eq!(ears.support(&path[1..], 1., 0.).tucked, 0);
        let tucked = path.map(|p| add(p, [0., 2., 0.]));
        assert!(!ears.blocked(tucked[0], tucked[1], 0.25));
        assert_eq!(ears.support(&tucked, 1., 0.).tucked, 1);
        let comb = |path: &mut [Point]| {
            ears.comb(path, [1., 0., 0.], Lay::flat(0.4, 1.), None, &scalp, &guard)
        };
        comb(&mut path);
        assert_eq!(path[0], root);
        assert!(path.windows(2).all(|s| !ears.blocked(s[0], s[1], 0.25)));
        assert!(dot(sub(path[1], path[0]), sub(path[2], path[1])) > 0.);
        let routed = path;
        comb(&mut path);
        assert_eq!(path, routed);
    }
}
