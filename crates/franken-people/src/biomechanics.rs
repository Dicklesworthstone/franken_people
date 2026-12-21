//! Contact and respiratory demonstrations use FrankenSim's actual constitutive kernels.
use crate::{Error, Result, bounded};
use fs_biomech::{
    airway::{Chest, OralSeal, Thorax},
    pulp::{FINGERTIP, Layered},
    respiration::OpenBreath,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct FingerContact {
    pub model: &'static str,
    pub depth_m: f64,
    pub speed_m_s: f64,
    pub total_thickness_m: f64,
    pub layer_compression_m: [f64; 4],
    pub pressure_pa: f64,
    pub elastic_force_n: f64,
    pub rate_factor: f64,
    pub effective_pressure_pa: f64,
    pub area_m2: f64,
    pub normal_force_n: f64,
    pub qualification: &'static str,
}

pub(crate) fn pad() -> Layered<4> {
    Layered {
        layers: FINGERTIP,
        radius_m: 0.009,
        max_area_m2: 0.00012,
        rate_s_m: 1.5,
    }
}

pub fn fingertip(depth_m: f64, speed_m_s: f64) -> Result<FingerContact> {
    bounded("depth_m", depth_m, 0., 0.1)?;
    bounded("speed_m_s", speed_m_s, -5., 5.)?;
    let pad = pad();
    let full = || {
        Error::new(
            "outside_model",
            "The contact would exhaust the four-layer stack",
            format!(
                "Supply indentation below {:.3} mm. Full compression has no finite pressure in this model.",
                pad.thickness() * 1000.
            ),
        )
    };
    let pressure_pa = pad.pressure(depth_m).ok_or_else(full)?;
    let normal_force_n = pad.force(depth_m, speed_m_s).ok_or_else(full)?;
    let rate_factor = (1. + pad.rate_s_m * speed_m_s).max(0.);
    let layer_compression_m = pad
        .layers
        .map(|l| l.thickness_m * pressure_pa / (l.modulus_pa + pressure_pa));
    Ok(FingerContact {
        model: "fs-biomech/pulp/FINGERTIP",
        depth_m,
        speed_m_s,
        total_thickness_m: pad.thickness(),
        layer_compression_m,
        pressure_pa,
        rate_factor,
        elastic_force_n: pressure_pa * pad.area(depth_m),
        effective_pressure_pa: pressure_pa * rate_factor,
        area_m2: pad.area(depth_m),
        normal_force_n,
        qualification: "Nominal four-layer pad. Geometry, rate and material values are illustrative.",
    })
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BreathSegment {
    pub duration_ms: u32,
    pub pressure_pa: f64,
    pub out_l_s: f64,
}

pub const PHRASE: [BreathSegment; 3] = [
    BreathSegment {
        duration_ms: 500,
        pressure_pa: 400.,
        out_l_s: 1.,
    },
    BreathSegment {
        duration_ms: 100,
        pressure_pa: 0.,
        out_l_s: 0.,
    },
    BreathSegment {
        duration_ms: 300,
        pressure_pa: -850.,
        out_l_s: 0.,
    },
];

#[derive(Debug, Serialize)]
pub struct AirBudget {
    pub model: &'static str,
    pub elapsed_ms: u32,
    pub start_l: f64,
    pub end_l: f64,
    pub inhaled_l: f64,
    pub exhaled_l: f64,
    pub closure_error_l: f64,
    pub history: Vec<AirSample>,
    pub qualification: &'static str,
}

#[derive(Debug, Serialize)]
pub struct AirSample {
    pub end_ms: u32,
    pub pressure_pa: f64,
    pub volume_above_residual_l: f64,
    pub inhaled_l: f64,
    pub exhaled_l: f64,
}

fn respiratory_model() -> Result<OpenBreath> {
    // The explicit example card is shared with fs-biomech's respiratory trainer.
    let chest = Chest {
        capacity: 0.005,
        initial: 0.003,
        resting: 0.0014,
        compliance: 1e-6,
        left_fraction: 0.45,
        resistance: [300_000., 250_000.],
        diaphragm_fraction: 0.6,
        diaphragm_area: 0.03,
    };
    let invalid = || {
        Error::new(
            "internal",
            "FrankenSim declined the airway card",
            "Check the fs-biomech revision.",
        )
    };
    let lungs = Thorax::new(chest).ok_or_else(invalid)?;
    let mouth = OralSeal::new(0.095, 0.0055, 0.020, 0.012).ok_or_else(invalid)?;
    OpenBreath::new(lungs, mouth, 1e-4).ok_or_else(invalid)
}

pub fn breathe(segments: &[BreathSegment]) -> Result<AirBudget> {
    if segments.is_empty()
        || segments.len() > 256
        || segments
            .iter()
            .map(|s| u64::from(s.duration_ms))
            .sum::<u64>()
            > 60_000
    {
        return Err(Error::new(
            "invalid_phrase",
            "Require 1–256 segments totaling at most 60 s",
            "Start with people breathe --json.",
        ));
    }
    let mut model = respiratory_model()?;
    let start_l = model.volume_m3() * 1000.;
    let (mut elapsed, mut inhaled, mut exhaled) = (0u32, 0., 0.);
    let mut history = Vec::new();
    for (i, s) in segments.iter().enumerate() {
        bounded("duration_ms", s.duration_ms as f64, 1., 60000.)?;
        bounded("pressure_pa", s.pressure_pa, -3000., 2500.)?;
        bounded("out_l_s", s.out_l_s, 0., 20.)?;
        let mut incoming = 0.;
        for _ in 0..s.duration_ms {
            let flow=model.advance_ms(s.pressure_pa,s.out_l_s*0.001).map_err(|why|
                Error::new("outside_model",format!("Segment {i} at {elapsed} ms failed. {why}"),
                "Use positive pressure for outgoing flow, reduce demand or add an inspiratory segment."))?;
            // m³/s × 1 ms × 1000 L/m³
            incoming += flow;
            elapsed += 1;
        }
        let outgoing = s.duration_ms as f64 * s.out_l_s / 1000.;
        inhaled += incoming;
        exhaled += outgoing;
        history.push(AirSample {
            end_ms: elapsed,
            pressure_pa: s.pressure_pa,
            volume_above_residual_l: model.volume_m3() * 1000.,
            inhaled_l: incoming,
            exhaled_l: outgoing,
        });
    }
    let end_l = model.volume_m3() * 1000.;
    Ok(AirBudget {
        model: "fs-biomech/Chest+Thorax+OralSeal+OpenBreath",
        elapsed_ms: elapsed,
        start_l,
        end_l,
        inhaled_l: inhaled,
        exhaled_l: exhaled,
        closure_error_l: end_l - start_l - inhaled + exhaled,
        history,
        qualification: "Example respiratory card with imposed pressure and expiratory flow. No individual or pediatric calibration.",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finite_stack() {
        assert_eq!(fingertip(0., 0.).unwrap().normal_force_n, 0.);
        let mut prev = 0.;
        for d in [0.0001, 0.001, 0.002, 0.004] {
            let response = fingertip(d, 0.).unwrap();
            assert!(response.pressure_pa > prev);
            assert!((response.layer_compression_m.iter().sum::<f64>() - d).abs() < 1e-10);
            assert_eq!(response.normal_force_n, pad().force(d, 0.).unwrap());
            assert!(fingertip(d, 0.2).unwrap().normal_force_n > response.normal_force_n);
            assert_eq!(fingertip(d, -2.).unwrap().normal_force_n, 0.);
            prev = response.pressure_pa;
        }
        assert!(fingertip(pad().thickness(), 0.).is_err());
        assert!(fingertip(f64::NAN, 0.).is_err());
    }
    #[test]
    fn timed_pressure() {
        let b = breathe(&PHRASE).unwrap();
        assert_eq!(b.elapsed_ms, 900);
        assert!((b.history[0].volume_above_residual_l - 2.5).abs() < 1e-10);
        assert!(b.closure_error_l.abs() < 1e-9 && b.inhaled_l > 0.);
        assert!(
            breathe(&[BreathSegment {
                duration_ms: 5,
                pressure_pa: -30.,
                out_l_s: 0.2
            }])
            .is_err()
        );
        assert!(
            breathe(&[BreathSegment {
                duration_ms: 5000,
                pressure_pa: 400.,
                out_l_s: 1.
            }])
            .is_err()
        );
    }
}
