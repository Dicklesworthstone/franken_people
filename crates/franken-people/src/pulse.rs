//! Prescribed vehicle speed loss with a passive unilateral restraint in one dimension.
//! In the accelerating cabin, forward displacement and velocity are positive.
//! A discrete gradient makes stored energy, damper loss and work independently auditable.
use crate::{Error, Result, bounded};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pulse {
    pub delta_v_m_s: f64,
    pub pulse_s: f64,
    pub slack_m: f64,
    pub stiffness_n_m: f64,
    pub damping_n_s_m: f64,
    pub observe_s: f64,
    pub step_s: f64,
}
impl Default for Pulse {
    fn default() -> Self {
        Self {
            delta_v_m_s: 10.,
            pulse_s: 0.12,
            slack_m: 0.018,
            stiffness_n_m: 32_000.,
            damping_n_s_m: 850.,
            observe_s: 0.45,
            step_s: 0.00025,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct RestraintSample {
    pub time_s: f64,
    pub travel_m: f64,
    pub relative_speed_m_s: f64,
    pub cabin_deceleration_m_s2: f64,
    pub belt_force_n: f64,
    pub occupant_deceleration_m_s2: f64,
}

#[derive(Debug, Serialize)]
pub struct RestraintReport {
    pub model: &'static str,
    pub assumptions: &'static str,
    pub mass_kg: f64,
    pub input: Pulse,
    pub engagement_s: Option<f64>,
    pub max_forward_travel_m: f64,
    pub peak_force_n: f64,
    pub peak_deceleration_m_s2: f64,
    pub impulse_n_s: f64,
    pub momentum_error_n_s: f64,
    pub energy: Energy,
    pub step_halving_change_n: f64,
    pub steps: usize,
    pub history: Vec<RestraintSample>,
    pub bruise: &'static str,
    pub fracture: &'static str,
    pub limitation: &'static str,
}

#[derive(Debug, Serialize, Default)]
pub struct Energy {
    pub cabin_frame_work_j: f64,
    pub absorbed_j: f64,
    pub stored_j: f64,
    pub relative_kinetic_j: f64,
    pub balance_error_j: f64,
}

impl Pulse {
    pub fn validate(&self) -> Result<()> {
        bounded("delta_v_m_s", self.delta_v_m_s, 0., 50.)?;
        bounded("pulse_s", self.pulse_s, 0.015, 0.6)?;
        bounded("slack_m", self.slack_m, 0., 0.5)?;
        bounded("stiffness_n_m", self.stiffness_n_m, 1., 1_000_000.)?;
        bounded("damping_n_s_m", self.damping_n_s_m, 0., 10_000.)?;
        bounded("observe_s", self.observe_s, self.pulse_s, 2.)?;
        bounded("step_s", self.step_s, 0.000025, 0.002)?;
        Ok(())
    }
    /// Integral of a half-sine deceleration, including the partial last step.
    fn velocity_loss(&self, t: f64) -> f64 {
        let phase = (t / self.pulse_s).clamp(0., 1.) * std::f64::consts::PI;
        0.5 * self.delta_v_m_s * (1. - phase.cos())
    }

    // Integrate the tension-only force along one linear-in-time displacement step.
    fn forces(&self, x0: f64, u: f64, h: f64) -> (f64, f64) {
        let a = x0 - self.slack_m;
        let b = a + u * h;
        let contact = if a >= 0. && b >= 0. {
            1.
        } else if a <= 0. && b <= 0. {
            0.
        } else {
            a.max(b) / (a - b).abs()
        };
        let elastic = 0.5 * self.stiffness_n_m * (a.max(0.) + b.max(0.)) * contact;
        let dissipative = self.damping_n_s_m * u.max(0.) * contact;
        (elastic, dissipative)
    }

    fn integrate(&self, m: f64, n: usize, record: bool) -> RestraintReport {
        let h = self.observe_s / n as f64;
        let mut x = 0.;
        let mut v = 0.;
        let mut impulse = 0.;
        let mut peak = 0_f64;
        let mut furthest = 0_f64;
        let mut first = None;
        let mut energy = Energy::default();
        let mut history = Vec::new();
        let stride = n.div_ceil(400);
        if record {
            history.push(RestraintSample {
                time_s: 0.,
                travel_m: 0.,
                relative_speed_m_s: 0.,
                cabin_deceleration_m_s2: 0.,
                belt_force_n: 0.,
                occupant_deceleration_m_s2: 0.,
            });
        }
        for k in 0..n {
            let t0 = h * k as f64;
            let t1 = h * (k + 1) as f64;
            let loss = self.velocity_loss(t1) - self.velocity_loss(t0);
            let free = v + 0.5 * loss;
            // Solve the monotone midpoint momentum equation, including slack crossings.
            let (spring, damping) = self.forces(x, free, h);
            let mut lo = free - 0.5 * h * (spring + damping) / m;
            let mut hi = free;
            if hi != lo {
                for _ in 0..48 {
                    let mid = 0.5 * (lo + hi);
                    let (spring, damping) = self.forces(x, mid, h);
                    if mid + 0.5 * h * (spring + damping) / m > free {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
            }
            let u = 0.5 * (lo + hi);
            let (spring, damping) = self.forces(x, u, h);
            let force = spring + damping;
            if force > 0. && first.is_none() {
                first = Some(if u > 0. {
                    t0 + ((self.slack_m - x) / u).clamp(0., h)
                } else {
                    t0
                });
            }
            energy.cabin_frame_work_j += m * loss * u;
            energy.absorbed_j += damping * u * h;
            impulse += force * h;
            x += u * h;
            v += loss - force * h / m;
            let new_peak = force > peak;
            peak = peak.max(force);
            furthest = furthest.max(x);
            if record && ((k + 1).is_multiple_of(stride) || k + 1 == n || new_peak) {
                let point = RestraintSample {
                    time_s: t1,
                    travel_m: x,
                    relative_speed_m_s: v,
                    cabin_deceleration_m_s2: loss / h,
                    belt_force_n: force,
                    occupant_deceleration_m_s2: force / m,
                };
                // Retain the true peak even if the history is sampled more sparsely.
                if new_peak
                    && k > 0
                    && !k.is_multiple_of(stride)
                    && history
                        .last()
                        .is_some_and(|s| s.time_s == t0 && s.belt_force_n > 0.)
                {
                    if let Some(last) = history.last_mut() {
                        *last = point;
                    }
                } else {
                    history.push(point);
                }
            }
        }
        energy.stored_j = 0.5 * self.stiffness_n_m * (x - self.slack_m).max(0.).powi(2);
        energy.relative_kinetic_j = 0.5 * m * v * v;
        energy.balance_error_j = energy.cabin_frame_work_j
            - energy.absorbed_j
            - energy.stored_j
            - energy.relative_kinetic_j;
        RestraintReport {
            model: "frankenpeople.restraint/1",
            assumptions: "One point mass, prescribed half-sine cabin braking, forward-only elastic belt, loading-only damping, no other contacts.",
            mass_kg: m,
            input: *self,
            engagement_s: first,
            max_forward_travel_m: furthest,
            peak_force_n: peak,
            peak_deceleration_m_s2: peak / m,
            impulse_n_s: impulse,
            momentum_error_n_s: m * (self.delta_v_m_s - v) - impulse,
            energy,
            step_halving_change_n: 0.,
            steps: n,
            history,
            bruise: "unknown",
            fracture: "unknown",
            limitation: "No local tissue stresses or injury calibration. No safety or injury conclusion can be drawn.",
        }
    }

    pub fn simulate(&self, mass_kg: f64) -> Result<RestraintReport> {
        self.validate()?;
        bounded("mass_kg", mass_kg, 5., 350.)?;
        if self.step_s * (self.stiffness_n_m / mass_kg).sqrt() > 0.25
            || self.step_s > self.pulse_s / 32.
        {
            return Err(Error::new(
                "outside_model",
                "Time step under-resolves this pulse or belt stiffness",
                "Reduce step_s to 0.0001 s.",
            ));
        }
        let n = (self.observe_s / self.step_s).ceil() as usize;
        let coarse = self.integrate(mass_kg, n, false);
        let mut refined = self.integrate(mass_kg, n * 2, true);
        refined.step_halving_change_n = (coarse.peak_force_n - refined.peak_force_n).abs();
        Ok(refined)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn impulse_and_work() {
        for mass in [17.009713875, 55., 83.91458845, 170.] {
            let a = Pulse::default().simulate(mass).unwrap();
            assert!(
                a.engagement_s.unwrap() > 0.
                    && a.peak_force_n > 0.
                    && a.max_forward_travel_m > a.input.slack_m
            );
            assert!(a.energy.absorbed_j >= 0. && a.energy.balance_error_j.abs() < 1e-7);
            assert!(a.momentum_error_n_s.abs() < 1e-8);
            assert!(a.step_halving_change_n / a.peak_force_n < 0.01);
            assert!(a.history.iter().all(|s| s.belt_force_n >= 0.));
            assert!(a.history.iter().any(|s| s.belt_force_n == a.peak_force_n));
            assert_eq!(a.fracture, "unknown");
            assert_eq!(a.bruise, "unknown");
        }
    }
    #[test]
    fn passive_and_invalid() {
        let p = Pulse {
            delta_v_m_s: 0.,
            ..Pulse::default()
        };
        let r = p.simulate(50.).unwrap();
        assert!(r.engagement_s.is_none());
        assert_eq!(r.peak_force_n, 0.);
        let free = Pulse {
            slack_m: 0.5,
            delta_v_m_s: 0.1,
            ..p
        }
        .simulate(80.)
        .unwrap();
        assert_eq!(free.peak_force_n, 0.);
        assert!((free.max_forward_travel_m - 0.039).abs() < 1e-9);
        assert!(
            Pulse {
                stiffness_n_m: -1.,
                ..p
            }
            .simulate(80.)
            .is_err()
        );
        assert!(
            Pulse {
                step_s: 0.002,
                stiffness_n_m: 1e6,
                ..p
            }
            .simulate(5.)
            .is_err()
        );
    }
}
