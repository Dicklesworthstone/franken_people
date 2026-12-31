//! Put one or both hands on fixed points. The legs never move, so planted feet stay planted.
//! A two-bone construction seeds a bounded, damped least squares solve on the pose controls.
use crate::{
    Body, Error, Frame, Point, Pose, Result, Side, bounded, controls,
    hand::Digits,
    linear::{Matrix, eigen, solve},
    math::*,
    rig::{TRUNK, collar, inverse, product},
};
use serde::{Deserialize, Serialize};

const X: Point = [1., 0., 0.];
const Y: Point = [0., 1., 0.];
const Z: Point = [0., 0., 1.];
const DOWN: Point = [0., 0., -1.];

/// A target counts as reached inside this distance.
pub const REACH_TOLERANCE_MM: f64 = 0.5;
const ITERATIONS: usize = 160;
const EXACT_M: f64 = 1e-9;
/// Metres of position error that one radian of palm error is worth.
const PALM_M: f64 = 0.04;
const STEP_RAD: f64 = 0.3;

/// The part of the hand placed on the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Site {
    /// Skin at the middle of the palm.
    #[default]
    Palm,
    /// Wrist joint centre.
    Wrist,
    /// Tip of the index finger, with the finger posture of the starting pose.
    Index,
    /// Between the thumb and the pad nearest to it, with the posture of the starting pose. This
    /// is where a pinch holds something.
    Pinch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    pub side: Side,
    pub target_m: Point,
    #[serde(default)]
    pub site: Site,
    /// Direction out of the palm. Position takes priority.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palm: Option<Point>,
    /// Direction from the shoulder that the elbow should favour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elbow: Option<Point>,
}

impl Goal {
    pub fn new(side: Side, target_m: Point) -> Self {
        Self {
            side,
            target_m,
            site: Site::default(),
            palm: None,
            elbow: None,
        }
    }
    pub(crate) fn validate(&self) -> Result<()> {
        for v in self.target_m {
            bounded("target_m", v, -1000., 1000.)?;
        }
        for (name, direction) in [("palm", self.palm), ("elbow", self.elbow)] {
            if let Some(d) = direction
                && !(length(d).is_finite() && length(d) > 1e-6)
            {
                return Err(Error::new(
                    "invalid_target",
                    format!("The {name} direction must be a finite nonzero vector"),
                    "Use a direction such as 0,-1,0 for the front.",
                ));
            }
        }
        Ok(())
    }
}

pub(crate) fn validate_goals(goals: &[Goal]) -> Result<()> {
    if goals.is_empty() || goals.len() > 2 || (goals.len() == 2 && goals[0].side == goals[1].side) {
        return Err(Error::new(
            "invalid_target",
            "Give one target, or one for each hand",
            "Use --left X,Y,Z and --right X,Y,Z in metres.",
        ));
    }
    goals.iter().try_for_each(Goal::validate)
}

#[derive(Debug, Clone, Serialize)]
pub struct GoalResult {
    pub side: Side,
    pub site: Site,
    pub target_m: Point,
    /// Where the hand ends up. For an unreachable target this is the closest point found.
    pub achieved_m: Point,
    pub residual_mm: f64,
    pub palm_error_deg: Option<f64>,
    pub reached: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReachStep {
    pub achieved_m: Vec<Point>,
    pub residual_mm: Vec<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReachReport {
    pub reached: bool,
    pub goals: Vec<GoalResult>,
    pub iterations: usize,
    /// Largest over smallest singular value of the position Jacobian, per radian.
    pub condition: f64,
    /// Controls resting on a limit, including the combined shoulder envelope.
    pub active_limits: Vec<String>,
    pub trunk_used: bool,
    pub trace: Vec<ReachStep>,
}

struct Dof {
    key: String,
    side: Option<Side>,
    name: &'static str,
    min: f64,
    max: f64,
    /// Willingness to move. The arm goes first, then the wrist, then the trunk.
    gain: f64,
}

/// A point carried by one joint, plus the bind direction out of the palm.
struct Anchor {
    joint: usize,
    rest: Point,
    palm: Point,
}

struct Problem<'a> {
    body: &'a Body,
    base: &'a Pose,
    goals: &'a [Goal],
    anchors: Vec<Anchor>,
    dofs: Vec<Dof>,
}

struct State {
    q: Vec<f64>,
    frame: Frame,
    points: Vec<Point>,
}

struct Solution {
    state: State,
    iterations: usize,
    trace: Vec<ReachStep>,
}

/// Half-axes of the combined shoulder range, in degrees.
const LIFT: f64 = 170.;
const SPREAD: f64 = 165.;

fn envelope(lift: f64, lateral: f64) -> f64 {
    (lift.max(0.) / LIFT).hypot(lateral.max(0.) / SPREAD)
}

impl<'a> Problem<'a> {
    fn new(body: &'a Body, base: &'a Pose, goals: &'a [Goal], trunk: bool) -> Result<Self> {
        let mut dofs = Vec::new();
        let mut add = |side: Option<Side>, name: &'static str, gain: f64| {
            let key = side.map_or_else(|| name.to_string(), |s| format!("{}.{name}", s.name()));
            if let Some(c) = controls().iter().find(|c| c.name == key) {
                dofs.push(Dof {
                    key,
                    side,
                    name,
                    min: c.min_deg,
                    max: match (name, side) {
                        ("elbow", Some(side)) => body.elbow_limit(side).max_deg,
                        _ => c.max_deg,
                    },
                    gain,
                });
            }
        };
        for g in goals {
            for name in ["shoulder", "abduct", "arm_twist", "elbow"] {
                add(Some(g.side), name, 1.);
            }
            if g.site != Site::Wrist || g.palm.is_some() {
                let free = if g.palm.is_some() { 0.8 } else { 0.2 };
                for name in ["pronate", "wrist", "deviation"] {
                    add(Some(g.side), name, free);
                }
            }
        }
        if trunk {
            for name in ["spine", "lean", "twist"] {
                add(None, name, 0.3);
            }
        }
        Ok(Self {
            body,
            base,
            goals,
            anchors: goals.iter().map(|g| body.anchor(base, g)).collect(),
            dofs,
        })
    }

    fn pose(&self, q: &[f64]) -> Pose {
        let mut p = self.base.clone();
        for (d, &v) in self.dofs.iter().zip(q) {
            p.angles_deg.insert(d.key.clone(), v);
        }
        p
    }

    fn slot(&self, side: Side, name: &str) -> Option<usize> {
        self.dofs
            .iter()
            .position(|d| d.side == Some(side) && d.name == name)
    }

    /// Project onto the joint ranges and the combined shoulder envelope.
    fn clamp(&self, q: &mut [f64]) {
        for (v, d) in q.iter_mut().zip(&self.dofs) {
            *v = v.clamp(d.min, d.max);
        }
        for g in self.goals {
            if let (Some(i), Some(j)) = (self.slot(g.side, "shoulder"), self.slot(g.side, "abduct"))
            {
                let e = envelope(q[i], q[j]);
                if e > 1. {
                    for k in [i, j] {
                        if q[k] > 0. {
                            q[k] /= e;
                        }
                    }
                }
            }
        }
    }

    fn evaluate(&self, mut q: Vec<f64>) -> Result<State> {
        self.clamp(&mut q);
        let frame = self.body.articulate(&self.pose(&q))?;
        let points = self
            .anchors
            .iter()
            .map(|a| frame.transform(self.body, a.joint, a.rest))
            .collect();
        Ok(State { q, frame, points })
    }

    /// Linear and angular velocity of an anchor for one radian of a control.
    fn column(&self, s: &State, d: &Dof, goal: usize) -> (Point, Point) {
        let (heads, world) = (&s.frame.heads, &s.frame.world);
        let p = s.points[goal];
        let turn = |axis: Point, rate: f64, pivot: Point| {
            (mul(cross(axis, sub(p, pivot)), rate), mul(axis, rate))
        };
        let sum = |a: (Point, Point), b: (Point, Point)| (add(a.0, b.0), add(a.1, b.1));
        let zero = ([0.; 3], [0.; 3]);
        let value =
            |side: Option<Side>, name: &str| {
                self.dofs
                    .iter()
                    .zip(&s.q)
                    .find(|(x, _)| x.side == side && x.name == name)
                    .map_or_else(
                        || {
                            self.base.angle(&side.map_or_else(
                                || name.to_string(),
                                |s| format!("{}.{name}", s.name()),
                            ))
                        },
                        |(_, &v)| v,
                    )
            };
        let Some(side) = d.side else {
            let (twist, lean) = (value(None, "twist"), value(None, "lean"));
            return TRUNK.iter().fold(zero, |total, &(i, share)| {
                let parent = self.body.joints[i]
                    .parent
                    .map_or(Q::identity(), |k| world[k]);
                let direction = match d.name {
                    "twist" => rot(parent, Z),
                    "lean" => rot(compose(parent, axis(Z, twist * share)), Y),
                    // The flexion axis is the last factor, so the joint itself carries it.
                    _ => rot(
                        product(&[parent, axis(Z, twist * share), axis(Y, lean * share)]),
                        X,
                    ),
                };
                sum(total, turn(direction, share, heads[i]))
            });
        };
        if side != self.goals[goal].side {
            return zero;
        }
        let base = side.arm();
        let sign = side.sign();
        let v = |name: &str| value(Some(side), name);
        let (lift, lateral) = (v("shoulder"), v("abduct"));
        let trunk = self.body.joints[base - 2]
            .parent
            .map_or(Q::identity(), |k| world[k]);
        let lifted = compose(trunk, axis(X, -lift));
        let spread = compose(lifted, axis(Y, -sign * lateral));
        let upper = compose(spread, axis(Z, sign * v("arm_twist")));
        // The clavicle raises the shoulder without turning the arm.
        let shrug = |along: f64| {
            let e = lift.max(0.).hypot(lateral.max(0.));
            let (_, slope) = collar(e);
            if slope <= 0. || along <= 0. {
                return zero;
            }
            let lever = sub(heads[base], heads[base - 2]);
            (
                mul(cross(rot(trunk, Y), lever), -sign * slope * along / e),
                [0.; 3],
            )
        };
        match d.name {
            "shoulder" => sum(turn(rot(trunk, X), -1., heads[base]), shrug(lift)),
            "abduct" => sum(turn(rot(lifted, Y), -sign, heads[base]), shrug(lateral)),
            "arm_twist" => turn(rot(spread, Z), sign, heads[base]),
            "elbow" => turn(rot(upper, X), -1., heads[base + 2]),
            "pronate" => {
                let along = rot(compose(upper, axis(X, -v("elbow"))), DOWN);
                sum(
                    turn(along, sign * 0.5, heads[base + 2]),
                    turn(along, sign * 0.5, heads[base + 3]),
                )
            }
            _ => {
                let hand = self.body.hand_axes(side);
                let radial = cross(hand.line, hand.radial);
                let wrist = world[base + 4];
                let direction = if d.name == "deviation" {
                    rot(wrist, unit(radial))
                } else {
                    rot(
                        compose(wrist, inverse(axis(radial, v("deviation")))),
                        unit(cross(hand.line, hand.palm)),
                    )
                };
                turn(direction, 1., heads[base + 4])
            }
        }
    }

    fn palm_direction(&self, s: &State, goal: usize) -> Point {
        let a = &self.anchors[goal];
        rot(s.frame.world[a.joint], a.palm)
    }

    /// Stacked errors to remove and the matching Jacobian rows.
    fn rows(&self, s: &State, palms: bool) -> (Vec<f64>, Matrix) {
        let mut errors = Vec::new();
        let mut rows = Matrix::new();
        for (k, g) in self.goals.iter().enumerate() {
            let columns: Vec<_> = self.dofs.iter().map(|d| self.column(s, d, k)).collect();
            let gap = sub(g.target_m, s.points[k]);
            for c in 0..3 {
                errors.push(gap[c]);
                rows.push(columns.iter().map(|(linear, _)| linear[c]).collect());
            }
            if let Some(facing) = g.palm.filter(|_| palms) {
                let now = self.palm_direction(s, k);
                let facing = unit(facing);
                let mut turn = cross(now, facing);
                if length(turn) < 1e-9 {
                    turn = cross(now, if now[0].abs() < 0.8 { X } else { Y });
                }
                let first = unit(turn);
                let second = cross(now, first);
                let angle = length(cross(now, facing)).atan2(dot(now, facing));
                for (direction, error) in [(first, angle), (second, 0.)] {
                    errors.push(PALM_M * error);
                    rows.push(
                        columns
                            .iter()
                            .map(|(_, angular)| PALM_M * dot(direction, *angular))
                            .collect(),
                    );
                }
            }
        }
        (errors, rows)
    }

    fn cost(&self, s: &State, palms: bool) -> f64 {
        self.goals
            .iter()
            .enumerate()
            .map(|(k, g)| {
                let gap = sub(g.target_m, s.points[k]);
                let turn = g.palm.filter(|_| palms).map_or(0., |facing| {
                    PALM_M * angle(self.palm_direction(s, k), facing)
                });
                dot(gap, gap) + turn * turn
            })
            .sum()
    }

    /// Outward normal of the combined shoulder envelope, for each arm resting on it.
    fn walls(&self, q: &[f64]) -> Vec<[(usize, f64); 2]> {
        let mut out: Vec<[(usize, f64); 2]> = Vec::new();
        for g in self.goals {
            if let (Some(i), Some(j)) = (self.slot(g.side, "shoulder"), self.slot(g.side, "abduct"))
                && envelope(q[i], q[j]) > 1. - 1e-9
                && out.iter().all(|w| w[0].0 != i)
            {
                let (a, b) = (q[i].max(0.) / LIFT.powi(2), q[j].max(0.) / SPREAD.powi(2));
                let r = a.hypot(b);
                out.push([(i, a / r), (j, b / r)]);
            }
        }
        out
    }

    fn step(&self, s: &State, rows: &Matrix, errors: &[f64], damping: f64) -> Option<Vec<f64>> {
        // Start from the limits the error itself presses against. A trial step with every
        // joint free can press a limit only because of joints that are about to be held.
        let mut free: Vec<bool> = self
            .dofs
            .iter()
            .enumerate()
            .map(|(k, d)| {
                let pull: f64 = rows.iter().zip(errors).map(|(row, e)| row[k] * e).sum();
                !(s.q[k] <= d.min && pull < 0. || s.q[k] >= d.max && pull > 0.)
            })
            .collect();
        let mut rows = rows.clone();
        let mut walls = self.walls(&s.q);
        loop {
            let n = errors.len();
            let mut normal = vec![vec![0.; n]; n];
            for i in 0..n {
                for j in 0..=i {
                    let v: f64 = (0..free.len())
                        .filter(|&k| free[k])
                        .map(|k| rows[i][k] * rows[j][k] * self.dofs[k].gain)
                        .sum();
                    normal[i][j] = v;
                    normal[j][i] = v;
                }
                normal[i][i] += damping;
            }
            let y = solve(&normal, errors)?;
            let step: Vec<f64> = (0..free.len())
                .map(|k| {
                    if free[k] {
                        self.dofs[k].gain * (0..n).map(|i| rows[i][k] * y[i]).sum::<f64>()
                    } else {
                        0.
                    }
                })
                .collect();
            let mut held = false;
            for (k, d) in self.dofs.iter().enumerate() {
                let outward =
                    (s.q[k] <= d.min && step[k] < 0.) || (s.q[k] >= d.max && step[k] > 0.);
                if free[k] && outward {
                    free[k] = false;
                    held = true;
                }
            }
            // Slide along the envelope. Pushing through it and scaling back stops short of
            // the closest pose, because the way back is not square to an ellipse.
            walls.retain(|w| {
                let inside = w.iter().map(|&(k, n)| step[k] * n).sum::<f64>() <= 0.;
                if !inside {
                    for row in &mut rows {
                        let out: f64 = w.iter().map(|&(k, n)| row[k] * n).sum();
                        for &(k, n) in w {
                            row[k] -= out * n;
                        }
                    }
                    held = true;
                }
                inside
            });
            if !held {
                let peak = step.iter().fold(0_f64, |m, v| m.max(v.abs()));
                let scale = (STEP_RAD / peak.max(1e-300)).min(1.).to_degrees();
                return Some(step.iter().map(|v| v * scale).collect());
            }
        }
    }

    fn descend(&self, start: Vec<f64>, palms: bool) -> Result<Solution> {
        let mut state = self.evaluate(start)?;
        let mut cost = self.cost(&state, palms);
        let mut damping = 1e-4;
        let mut trace = vec![self.snapshot(&state)];
        let mut iterations = 0;
        while iterations < ITERATIONS && cost > EXACT_M * EXACT_M {
            iterations += 1;
            let (errors, rows) = self.rows(&state, palms);
            let mut improved = false;
            while damping < 1e6 {
                let Some(step) = self.step(&state, &rows, &errors, damping) else {
                    damping *= 10.;
                    continue;
                };
                let q = state.q.iter().zip(&step).map(|(a, b)| a + b).collect();
                let next = self.evaluate(q)?;
                let value = self.cost(&next, palms);
                if value < cost {
                    improved = cost - value > 1e-12 * cost;
                    state = next;
                    cost = value;
                    damping = (damping * 0.2).max(1e-12);
                    break;
                }
                damping *= 5.;
            }
            trace.push(self.snapshot(&state));
            if !improved {
                break;
            }
        }
        Ok(Solution {
            state,
            iterations,
            trace,
        })
    }

    fn snapshot(&self, s: &State) -> ReachStep {
        ReachStep {
            achieved_m: s.points.clone(),
            residual_mm: self.residuals(s),
        }
    }

    fn residuals(&self, s: &State) -> Vec<f64> {
        self.goals
            .iter()
            .zip(&s.points)
            .map(|(g, &p)| dist(g.target_m, p) * 1000.)
            .collect()
    }

    fn reached(&self, s: &State) -> bool {
        self.residuals(s).iter().all(|&r| r <= REACH_TOLERANCE_MM)
    }

    /// Aim each arm with an exact two-bone triangle whose elbow favours a pole.
    fn aim(&self, start: &[f64], poles: Option<Point>) -> Result<Vec<f64>> {
        let mut q = start.to_vec();
        for (k, g) in self.goals.iter().enumerate() {
            let sign = g.side.sign();
            let pole = match (g.elbow, poles) {
                (_, Some(p)) => [p[0] * sign, p[1], p[2]],
                (Some(p), None) => p,
                (None, None) => [0.35 * sign, 0.25, -1.],
            };
            let base = g.side.arm();
            let at = |i: usize| self.body.joints[base + i].head_m;
            let (a, b) = (dist(at(0), at(2)), dist(at(2), at(4)));
            // The hand offset and the collar both depend on the arm, so repeat.
            for _ in 0..4 {
                let s = self.evaluate(q.clone())?;
                let trunk = self.body.joints[base - 2]
                    .parent
                    .map_or(Q::identity(), |j| s.frame.world[j]);
                let back = inverse(trunk);
                let offset = sub(s.points[k], s.frame.heads[base + 4]);
                let goal = rot(back, sub(sub(g.target_m, offset), s.frame.heads[base]));
                let r = length(goal).clamp((a - b).abs() + 1e-4, a + b - 1e-4);
                let line = if length(goal) > 1e-9 {
                    unit(goal)
                } else {
                    DOWN
                };
                let pole = rot(back, unit(pole));
                let mut side = sub(pole, mul(line, dot(pole, line)));
                if length(side) < 1e-6 {
                    side = cross(line, if line[0].abs() < 0.8 { X } else { Y });
                }
                let open = ((a * a + r * r - b * b) / (2. * a * r)).clamp(-1., 1.);
                let u = add(
                    mul(line, open),
                    mul(unit(side), (1. - open * open).max(0.).sqrt()),
                );
                let f = unit(sub(mul(line, r), mul(u, a)));
                let lateral = (sign * u[0]).clamp(-1., 1.).asin().to_degrees();
                let mut lift = (-u[1]).atan2(-u[2]).to_degrees();
                if lift < -90. {
                    lift += 360.;
                }
                let bent = rot(
                    inverse(compose(axis(X, -lift), axis(Y, -sign * lateral))),
                    f,
                );
                let interior = ((a * a + b * b - r * r) / (2. * a * b)).clamp(-1., 1.);
                let twist = if bent[0].hypot(bent[1]) > 1e-6 {
                    sign * bent[0].atan2(-bent[1]).to_degrees()
                } else {
                    0.
                };
                for (name, value) in [
                    ("shoulder", lift),
                    ("abduct", lateral),
                    ("arm_twist", twist),
                    ("elbow", 180. - interior.acos().to_degrees()),
                ] {
                    if let Some(i) = self.slot(g.side, name) {
                        q[i] = value;
                    }
                }
                self.clamp(&mut q);
            }
        }
        Ok(q)
    }

    fn attempt(&self, start: Vec<f64>) -> Result<Solution> {
        if self.goals.iter().all(|g| g.palm.is_none()) {
            return self.descend(start, false);
        }
        let first = self.descend(start, true)?;
        // Position wins where the palm and the target conflict.
        let mut last = self.descend(first.state.q.clone(), false)?;
        last.iterations += first.iterations;
        let mut trace = first.trace;
        trace.extend(last.trace.drain(1..));
        last.trace = trace;
        Ok(last)
    }

    /// Prefer a reached target, then a facing palm, then the least movement.
    fn score(&self, s: &State, start: &[f64]) -> f64 {
        let travel: f64 = self
            .dofs
            .iter()
            .zip(s.q.iter().zip(start))
            .map(|(d, (a, b))| (a - b).to_radians().powi(2) / d.gain)
            .sum();
        let turn: f64 = self
            .goals
            .iter()
            .enumerate()
            .filter_map(|(k, g)| Some(angle(self.palm_direction(s, k), g.palm?)))
            .sum();
        let miss: f64 = self.residuals(s).iter().sum();
        if self.reached(s) {
            travel.sqrt() + 4. * turn
        } else {
            1e6 + 1e3 * miss + travel.sqrt()
        }
    }

    fn run(&self) -> Result<Solution> {
        let start: Vec<f64> = self.dofs.iter().map(|d| self.base.angle(&d.key)).collect();
        // The starting posture comes first. A nearby target then moves the arm smoothly.
        let poled = self.goals.iter().any(|g| g.elbow.is_some());
        let mut best: Option<(f64, Solution)> = None;
        if !poled {
            let near = self.attempt(start.clone())?;
            if self.reached(&near.state) && self.goals.iter().all(|g| g.palm.is_none()) {
                return Ok(near);
            }
            best = Some((self.score(&near.state, &start), near));
        }
        let poles: &[Option<Point>] = if poled {
            &[None]
        } else {
            &[
                None,
                Some([1., 0.2, -0.2]),
                Some([0.4, 1., -0.1]),
                Some([0.2, 0.3, 1.]),
                Some([-0.4, -0.2, -1.]),
            ]
        };
        for &pole in poles {
            let next = self.attempt(self.aim(&start, pole)?)?;
            let score = self.score(&next.state, &start);
            if best.as_ref().is_none_or(|(b, _)| score < *b) {
                best = Some((score, next));
            }
        }
        let (_, mut last) = best
            .ok_or_else(|| Error::new("internal", "No reach was attempted", "Report this pose."))?;
        // Against its limits an arm creeps along a flat valley and can run out of steps 2 mm short.
        for _ in 0..4 {
            if last.iterations < ITERATIONS || self.reached(&last.state) {
                break;
            }
            let more = self.descend(last.state.q.clone(), false)?;
            let done = more.iterations < ITERATIONS;
            last.iterations += more.iterations;
            last.trace.extend(more.trace.into_iter().skip(1));
            last.state = more.state;
            if done {
                break;
            }
        }
        Ok(last)
    }

    fn report(&self, solution: Solution, trunk_used: bool) -> ReachReport {
        let s = &solution.state;
        let residuals = self.residuals(s);
        let goals: Vec<_> = self
            .goals
            .iter()
            .enumerate()
            .map(|(k, g)| GoalResult {
                side: g.side,
                site: g.site,
                target_m: g.target_m,
                achieved_m: s.points[k],
                residual_mm: residuals[k],
                palm_error_deg: g
                    .palm
                    .map(|facing| angle(self.palm_direction(s, k), facing).to_degrees()),
                reached: residuals[k] <= REACH_TOLERANCE_MM,
            })
            .collect();
        let (_, rows) = self.rows(s, false);
        let gram: Matrix = rows
            .iter()
            .map(|a| {
                rows.iter()
                    .map(|b| a.iter().zip(b).map(|(x, y)| x * y).sum())
                    .collect()
            })
            .collect();
        let spectrum = eigen(&gram);
        let condition = match (spectrum.first(), spectrum.last()) {
            (Some(low), Some(high)) if low.0 > 0. => (high.0 / low.0).sqrt(),
            _ => f64::INFINITY,
        };
        let mut active_limits: Vec<String> = self
            .dofs
            .iter()
            .zip(&s.q)
            .filter(|(d, v)| **v <= d.min + 1e-9 || **v >= d.max - 1e-9)
            .map(|(d, _)| d.key.clone())
            .collect();
        for g in self.goals {
            if let Some(i) = self.slot(g.side, "elbow")
                && self.dofs[i].max < crate::flexion::ELBOW_MAX_DEG
                && s.q[i] >= self.dofs[i].max - 1e-9
            {
                active_limits.push(format!("{}.forearm_contact", g.side.name()));
            }
            if let (Some(i), Some(j)) = (self.slot(g.side, "shoulder"), self.slot(g.side, "abduct"))
                && envelope(s.q[i], s.q[j]) > 1. - 1e-9
            {
                active_limits.push(format!("{}.elevation_envelope", g.side.name()));
            }
        }
        ReachReport {
            reached: goals.iter().all(|g| g.reached),
            goals,
            iterations: solution.iterations,
            condition,
            active_limits,
            trunk_used,
            trace: solution.trace,
        }
    }
}

/// Unsigned angle in radians, accurate near both ends of the range.
fn angle(a: Point, b: Point) -> f64 {
    let (a, b) = (unit(a), unit(b));
    length(cross(a, b)).atan2(dot(a, b))
}

impl Body {
    fn anchor(&self, pose: &Pose, g: &Goal) -> Anchor {
        let base = g.side.arm();
        let at = |i: usize| self.joints[base + i].head_m;
        let palm = self.hand_axes(g.side).palm;
        let (joint, rest) = match g.site {
            Site::Wrist => (base + 4, at(4)),
            Site::Index => (base + 11, self.joints[base + 11].tail_m),
            Site::Pinch => {
                let hand = self.hand_alone(g.side, &Digits::of(pose, g.side));
                (base + 4, self.pinch_point(g.side, |i| hand[i]))
            }
            Site::Palm => {
                let centre = mul(add(add(at(4), at(9)), at(21)), 1. / 3.);
                // Outermost skin in a narrow core under the palm centre.
                let depth = self
                    .vertices
                    .iter()
                    .map(|&v| sub(v, centre))
                    .filter(|&d| length(d) < 0.08)
                    .filter_map(|d| {
                        let along = dot(d, palm);
                        let aside = length(sub(d, mul(palm, along)));
                        (aside < 0.006).then_some(along)
                    })
                    .fold(0., f64::max);
                (base + 4, add(centre, mul(palm, depth)))
            }
        };
        Anchor { joint, rest, palm }
    }

    /// World position of a hand site in an evaluated pose.
    pub fn hand_m(&self, frame: &Frame, side: Side, site: Site) -> Result<Point> {
        frame.check(self)?;
        if site == Site::Pinch {
            let at = |i: usize| {
                (
                    frame.world[side.arm() + 4 + i],
                    frame.heads[side.arm() + 4 + i],
                )
            };
            return Ok(self.pinch_point(side, at));
        }
        let goal = Goal {
            site,
            ..Goal::new(side, [0.; 3])
        };
        let a = self.anchor(&Pose::default(), &goal);
        Ok(frame.transform(self, a.joint, a.rest))
    }

    /// Move the arms, and the trunk when `trunk` allows it, until each hand meets
    /// its target. The returned pose always satisfies every joint limit. Check
    /// `reached` before using it, because a target can be out of range.
    pub fn reach(&self, base: &Pose, goals: &[Goal], trunk: bool) -> Result<(Pose, ReachReport)> {
        base.validate()?;
        self.check_elbows(base)?;
        validate_goals(goals)?;
        let arms = Problem::new(self, base, goals, false)?;
        let first = arms.run()?;
        let (problem, solution, used) = if trunk && !arms.reached(&first.state) {
            let whole = Problem::new(self, base, goals, true)?;
            let second = whole.run()?;
            (whole, second, true)
        } else {
            (arms, first, false)
        };
        let pose = problem.pose(&solution.state.q);
        pose.validate()?;
        self.check_elbows(&pose)?;
        Ok((pose, problem.report(solution, used)))
    }

    /// Like `reach`, but a target out of range is an error that names the closest point.
    pub fn reach_exact(
        &self,
        base: &Pose,
        goals: &[Goal],
        trunk: bool,
    ) -> Result<(Pose, ReachReport)> {
        let (pose, report) = self.reach(base, goals, trunk)?;
        if let Some(miss) = report.goals.iter().find(|g| !g.reached) {
            let p = miss.achieved_m;
            return Err(Error::new(
                "unreachable",
                format!(
                    "The {} hand stops {:.1} mm short of its target. The closest point found is {:.4},{:.4},{:.4}",
                    miss.side.name(),
                    miss.residual_mm,
                    p[0],
                    p[1],
                    p[2]
                ),
                "Move the target or the body closer, or accept the closest point with --nearest.",
            ));
        }
        Ok((pose, report))
    }
}

#[cfg(test)]
#[path = "reach_tests.rs"]
mod tests;
