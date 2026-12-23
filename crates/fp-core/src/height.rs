use crate::{Error, Result, Sex};

// WHO standing height-for-age, 2–5 years, M column in cm, inclusive months 24..60.
// Transcribed from the unrounded monthly tables linked in docs/references.md.
const BOYS: [f64; 37] = [
    87.1161, 87.9720, 88.8065, 89.6197, 90.4120, 91.1828, 91.9327, 92.6631, 93.3753, 94.0711,
    94.7532, 95.4236, 96.0835, 96.7337, 97.3749, 98.0073, 98.6310, 99.2459, 99.8515, 100.4485,
    101.0374, 101.6186, 102.1933, 102.7625, 103.3273, 103.8886, 104.4473, 105.0041, 105.5596,
    106.1138, 106.6668, 107.2188, 107.7697, 108.3198, 108.8689, 109.4170, 109.9638,
];
const GIRLS: [f64; 37] = [
    85.7153, 86.5904, 87.4462, 88.2830, 89.1004, 89.8991, 90.6797, 91.4430, 92.1906, 92.9239,
    93.6444, 94.3533, 95.0515, 95.7399, 96.4187, 97.0885, 97.7493, 98.4015, 99.0448, 99.6795,
    100.3058, 100.9238, 101.5337, 102.1360, 102.7312, 103.3197, 103.9021, 104.4786, 105.0494,
    105.6148, 106.1748, 106.7295, 107.2788, 107.8227, 108.3613, 108.8948, 109.4233,
];

pub(crate) fn check_age(age_years: f64) -> Result<()> {
    if !(2.0..=5.0).contains(&age_years) {
        return Err(Error::new(
            "height_required",
            "The available height reference covers ages 24–60 months",
            "Give an explicit standing height, e.g. 168 cm or --height 1.68m.",
        ));
    }
    Ok(())
}

/// A population median for a synthetic subject. Fractional months use linear interpolation.
pub fn reference_height_m(sex: Sex, age_years: f64) -> Result<f64> {
    check_age(age_years)?;
    let data = match sex {
        Sex::Female => &GIRLS,
        Sex::Male => &BOYS,
    };
    let months = age_years * 12.0 - 24.0;
    let i = (months as usize).min(35);
    Ok((data[i] + (months - i as f64) * (data[i + 1] - data[i])) / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inclusive_and_fractional() {
        for (age, sex, m) in [
            (2.0, Sex::Female, 0.857153),
            (5.0, Sex::Male, 1.099638),
            (3.5, Sex::Male, 0.998515),
            (42.5 / 12.0, Sex::Female, 0.9936215),
        ] {
            assert!((reference_height_m(sex, age).unwrap() - m).abs() < 1e-12);
        }
        for age in [1.99, 5.01, f64::NAN] {
            assert!(reference_height_m(Sex::Female, age).is_err());
        }
    }
}
