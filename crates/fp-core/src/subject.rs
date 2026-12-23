use crate::{Error, Result, bounded, digest, reference_height_m};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sex {
    Male,
    Female,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Legs {
    Short,
    #[default]
    Average,
    Long,
}

/// Additional optional signed local shape controls in nominal morph units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Build {
    pub arms: f64,
    pub shoulders: f64,
    pub chest: f64,
    pub waist: f64,
    pub hips: f64,
    pub thigh: f64,
    pub calf: f64,
    pub neck: f64,
    pub torso: f64,
}
impl Build {
    pub fn validate(self) -> Result<()> {
        self.normalized().map(|_| ())
    }

    fn normalized(mut self) -> Result<Self> {
        for (field, v) in [
            ("arms", &mut self.arms),
            ("shoulders", &mut self.shoulders),
            ("chest", &mut self.chest),
            ("waist", &mut self.waist),
            ("hips", &mut self.hips),
            ("thigh", &mut self.thigh),
            ("calf", &mut self.calf),
            ("neck", &mut self.neck),
            ("torso", &mut self.torso),
        ] {
            bounded(field, *v, -1.0, 1.0)?;
            // Retain the full precision of the dimensionless controls.
            if *v == 0.0 {
                *v = 0.0;
            }
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub sex: Sex,
    pub age_years: f64,
    pub height_m: Option<f64>,
    pub mass_kg: f64,
    #[serde(default)]
    pub legs: Legs,
    #[serde(default)]
    pub body_fat_percent: Option<f64>,
    #[serde(default)]
    pub muscularity: Option<f64>,
    #[serde(default)]
    pub build: Build,
    /// Which individual face to draw around the average for this sex and size. 0 is the
    /// average itself and is left out, so that earlier requests keep their identity.
    #[serde(default, skip_serializing_if = "average")]
    pub face: u32,
}

fn average(face: &u32) -> bool {
    *face == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeightSource {
    Supplied,
    WhoMedian24To60Months,
}

/// A resolved, normalized request. Regenerate from the request when reading external data.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Person {
    pub id: String,
    pub request: Request,
    pub height_m: f64,
    pub height_source: HeightSource,
    pub requested_fat_mass_kg: Option<f64>,
    pub requested_fat_free_mass_kg: Option<f64>,
}

// Conversion noise from equivalent customary and SI input should not split identities.
fn canonical(x: f64) -> f64 {
    let rounded = (x * 1e10).round() / 1e10;
    if rounded == 0.0 { 0.0 } else { rounded }
}

impl Request {
    fn identity(&self, height_m: f64, source: HeightSource) -> Result<String> {
        let bytes = serde_json::to_vec(&("frankenpeople.request/1", self, height_m, source))
            .map_err(Error::json)?;
        Ok(format!("fp1_{}", digest(&bytes)))
    }

    /// Check an original stored request against its key before interpreting it
    /// under today's rules. Returns the current identity, never a replacement
    /// database key. Callers must distinguish it from the key they looked up.
    pub fn resolve_stored(&self, stored_id: &str) -> Result<Person> {
        let person = self.resolve()?;
        if person.id != stored_id {
            // Older writers kept signed build zeros and interpolated height
            // before rounding age. Verify those exact bytes, never a guessed ID.
            let mut old = person.request.clone();
            old.build = self.build;
            let height = match old.height_m {
                Some(h) => h,
                None => canonical(reference_height_m(self.sex, self.age_years)?),
            };
            if old.identity(height, person.height_source)? != stored_id {
                return Err(Error::new(
                    "identity_mismatch",
                    "Stored ID does not match the recorded measurements",
                    "Restore an intact copy of the record.",
                ));
            }
        }
        Ok(person)
    }

    pub fn resolve(&self) -> Result<Person> {
        bounded("age_years", self.age_years, 2., 110.)?;
        bounded("mass_kg", self.mass_kg, 5., 350.)?;
        if let Some(f) = self.body_fat_percent {
            bounded("body_fat_percent", f, 0.5, 75.)?;
        }
        if let Some(m) = self.muscularity {
            bounded("muscularity", m, 0., 1.)?;
        }
        let mut request = self.clone();
        request.build = self.build.normalized()?;
        request.age_years = canonical(request.age_years);
        request.mass_kg = canonical(request.mass_kg);
        request.body_fat_percent = request.body_fat_percent.map(canonical);
        request.muscularity = request.muscularity.map(canonical);
        let (height_m, height_source) = match self.height_m {
            Some(h) => {
                let h = canonical(bounded("height_m", h, 0.55, 2.65)?);
                request.height_m = Some(h);
                (h, HeightSource::Supplied)
            }
            None => {
                // A value just outside the reference must not round into it.
                crate::height::check_age(self.age_years)?;
                (
                    canonical(reference_height_m(self.sex, request.age_years)?),
                    HeightSource::WhoMedian24To60Months,
                )
            }
        };
        let fat = request.body_fat_percent.map(|x| x * request.mass_kg / 100.);
        Ok(Person {
            id: request.identity(height_m, height_source)?,
            height_m,
            height_source,
            requested_fat_mass_kg: fat,
            requested_fat_free_mass_kg: fat.map(|m| request.mass_kg - m),
            request,
        })
    }
}
