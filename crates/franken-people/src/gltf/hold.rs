//! Opt-in geometric hold of both fitted soles over the delivered animation.
//! These are numerical enclosures. No directed rounding, dynamics, friction,
//! feasibility of a balance controller or guarantee about another viewer.
use super::{Buffer, Weights, support::BAND_M, y_up};
use crate::{
    Body, Error, Point, Result, Sample,
    math::{length, sub},
};
use interval::{Interval, Points};
use serde::Serialize;
use serde_json::{Value, json};

mod interval;
mod packed;
#[cfg(test)]
mod tests;

const TRAVEL: f64 = 0.002;
const FLOOR: f64 = 0.0015;
const MAX_DEPTH: u32 = 8;
const SIDES: [&str; 2] = ["L", "R"];

struct Term {
    joint: usize,
    arm: Point,
    weight: f64,
}

struct Site {
    vertex: usize,
    terms: Vec<Term>,
}

struct Joint {
    parent: Option<usize>,
    offset: Point,
    bind: Point,
    radius: f64,
    rest: [f64; 4],
    keys: Option<Vec<[f64; 4]>>,
}

struct Rig {
    joints: Vec<Joint>,
    times: Vec<f64>,
    root: Vec<Point>,
    soles: [Vec<Site>; 2],
    weight_sum: f64,
    position_error: f64,
}

#[derive(Clone, Copy, Serialize)]
struct Range {
    min_floor_m: f64,
    max_floor_m: f64,
    peak_displacement_m: f64,
}

impl Range {
    fn inside(&self) -> bool {
        self.min_floor_m >= -FLOOR && self.max_floor_m <= FLOOR && self.peak_displacement_m < TRAVEL
    }

    fn include(&mut self, other: Self) {
        self.min_floor_m = self.min_floor_m.min(other.min_floor_m);
        self.max_floor_m = self.max_floor_m.max(other.max_floor_m);
        self.peak_displacement_m = self.peak_displacement_m.max(other.peak_displacement_m);
    }
}

impl Default for Range {
    fn default() -> Self {
        Self {
            min_floor_m: f64::INFINITY,
            max_floor_m: f64::NEG_INFINITY,
            peak_displacement_m: 0.,
        }
    }
}

#[derive(Default, Serialize)]
struct Side {
    observed: Range,
    bound: Range,
    peak_vertex: usize,
    peak_time_s: f64,
}

fn unknown() -> Error {
    Error::new(
        "sole_hold_unknown",
        "Cannot bound this packed sole motion",
        "Check the time grid, LINEAR channels, skin weights and fixed sole patch or export without --verify-sole-hold.",
    )
}

struct Audit<'a> {
    rig: &'a Rig,
    target: Points,
    sides: [Side; 2],
    padding: f64,
    max_error: f64,
    pieces: usize,
    subdivisions: usize,
    max_depth: u32,
}

type Slice<'a> = (f64, &'a Points);

impl Audit<'_> {
    fn visit(
        &mut self,
        curve: &Interval<'_>,
        a: Slice<'_>,
        b: Slice<'_>,
        depth: u32,
    ) -> Result<()> {
        let h = (b.0 - a.0) * curve.seconds;
        let error = curve.acceleration * h * h / 8. + self.padding;
        let span = [a.0, b.0].map(|f| curve.start + f * curve.seconds);
        let mut bounds = [Range::default(); 2];
        let mut uncertain = None;
        for (i, side) in self.sides.iter_mut().enumerate() {
            let mut top = f64::INFINITY;
            let mut witness = Range::default();
            for (k, (_, points)) in [a, b].into_iter().enumerate() {
                let mut floor = f64::INFINITY;
                for (j, &p) in points[i].iter().enumerate() {
                    let d = length(sub(p, self.target[i][j]));
                    if !d.is_finite() {
                        return Err(unknown());
                    }
                    floor = floor.min(p[1]);
                    if d > side.observed.peak_displacement_m {
                        side.peak_vertex = self.rig.soles[i][j].vertex;
                        side.peak_time_s = span[k];
                        side.observed.peak_displacement_m = d;
                    }
                    witness.peak_displacement_m = witness.peak_displacement_m.max(d);
                    if k == 0 {
                        // The lowest vertex may switch. For a lift bound use
                        // one point whose chord stays low at BOTH ends.
                        top = top.min(p[1].max(b.1[i][j][1]));
                    }
                }
                witness.min_floor_m = witness.min_floor_m.min(floor);
                witness.max_floor_m = witness.max_floor_m.max(floor);
            }
            if !witness.inside() {
                return Err(Error::new(
                    "sole_hold_violated",
                    format!(
                        "{} sole at key interval {} [{:.9}, {:.9}] s reached {:.9} m travel and [{:.9}, {:.9}] m floor height",
                        SIDES[i],
                        curve.key,
                        span[0],
                        span[1],
                        witness.peak_displacement_m,
                        witness.min_floor_m,
                        witness.max_floor_m
                    ),
                    "Keep travel below 0.002 m and floor height within ±0.0015 m. Increase --fps, adjust the clip or remove --verify-sole-hold.",
                ));
            }
            side.observed.include(witness);
            // The norm of displacement on a chord is convex. Only its
            // deviation and the decoded position/time allowance remain.
            bounds[i] = Range {
                min_floor_m: witness.min_floor_m - error,
                max_floor_m: top + error,
                peak_displacement_m: witness.peak_displacement_m + error,
            };
            if !bounds[i].inside() {
                uncertain = Some(i);
            }
        }
        if let Some(i) = uncertain {
            if depth >= self.max_depth {
                return Err(Error::new(
                    "sole_hold_unknown",
                    format!(
                        "Unresolved {} sole at key interval {} [{:.9}, {:.9}] s after depth {depth} with {error:.9} m allowance",
                        SIDES[i], curve.key, span[0], span[1]
                    ),
                    "Increase --fps, adjust the clip or remove --verify-sole-hold.",
                ));
            }
            self.subdivisions += 1;
            let f = (a.0 + b.0) * 0.5;
            let mid = curve.points(f);
            self.visit(curve, a, (f, &mid), depth + 1)?;
            return self.visit(curve, (f, &mid), b, depth + 1);
        }
        self.max_error = self.max_error.max(error);
        self.pieces += 1;
        for (side, bound) in self.sides.iter_mut().zip(bounds) {
            side.bound.include(bound);
        }
        Ok(())
    }
}

pub(super) fn verify(
    body: &Body,
    data: &Buffer,
    doc: &Value,
    samples: &[Sample],
    weights: Weights,
    checkpoint: &mut dyn FnMut() -> Result<()>,
) -> Result<Value> {
    checkpoint()?;
    let rig = Rig::read(body, data, doc, samples, weights).ok_or_else(unknown)?;
    let first = Interval::new(&rig, 0).points(0.);
    let mut audit = Audit {
        rig: &rig,
        target: first.clone(),
        sides: rig.soles.each_ref().map(|sites| Side {
            peak_vertex: sites[0].vertex,
            ..Side::default()
        }),
        padding: 0.,
        max_error: 0.,
        pieces: 0,
        subdivisions: 0,
        max_depth: MAX_DEPTH,
    };
    let origin_error = length(sub(y_up(samples[0].frame.heads[0]), rig.root[0])) * rig.weight_sum
        + rig.position_error;
    let mut previous = first;
    let mut time_error = 0_f64;
    let mut position_error = 0_f64;
    let mut timing_m = 0_f64;
    for k in 0..samples.len() - 1 {
        checkpoint()?;
        let curve = Interval::new(&rig, k);
        let mut dt = 0_f64;
        let mut root_error = 0_f64;
        for j in [k, k + 1] {
            dt = dt.max((samples[j].time_s - rig.times[j]).abs());
            root_error = root_error.max(length(sub(y_up(samples[j].frame.heads[0]), rig.root[j])));
        }
        // The curve itself already uses the packed clock, weights and
        // orientations. Also allow for source-to-decoded clock and position
        // offsets. Include the first point in a displacement difference.
        let dp = root_error * rig.weight_sum + rig.position_error;
        time_error = time_error.max(dt);
        position_error = position_error.max(dp);
        timing_m = timing_m.max(curve.speed * dt);
        audit.padding = dp + origin_error + curve.speed * dt;
        let middle = curve.points(0.5);
        let end = curve.points(1.);
        audit.visit(&curve, (0., &previous), (0.5, &middle), 1)?;
        audit.visit(&curve, (0.5, &middle), (1., &end), 1)?;
        previous = end;
    }
    Ok(json!({
        "status":"verified", "scope":"two fixed soles, geometry only",
        "method":"numerical chord bounds without directed rounding",
        "interpolation":"LINEAR, shortest quaternion arc, normalize linear blend above dot 0.9995",
        "precision":"f32 attributes, binds, times and channels, f64 node constants and evaluation",
        "frame":"glTF world, +X left, +Y up, +Z anterior",
        "patch":"fixed vertices with bind Y below band, L positive X, R negative X",
        "bind_band_m":BAND_M, "target":"each packed vertex at first playback key",
        "interval_s":[rig.times[0], rig.times.last()], "fps":doc["asset"]["extras"]["playback"]["fps"],
        "key_intervals":samples.len()-1, "pieces":audit.pieces, "subdivisions":audit.subdivisions,
        "depth_limit":MAX_DEPTH, "max_allowance_m":audit.max_error,
        "max_time_error_s":time_error, "max_timing_effect_m":timing_m, "max_position_error_m":position_error,
        "travel_exclusive_m":TRAVEL, "floor_inclusive_m":[-FLOOR,FLOOR],
        "L":audit.sides[0],"R":audit.sides[1]
    }))
}
