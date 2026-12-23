//! Versioned identity, units, input grammar and errors shared by every host.
#![forbid(unsafe_code)]

mod description;
mod height;
mod input;
mod subject;

pub use description::{Units, measurements, parse, parse_with_units};
pub use height::reference_height_m;
pub use input::{json_input, read_json};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
pub use subject::{Build, HeightSource, Legs, Person, Request, Sex};

pub const EXAMPLE_ADULT: &str =
    "34 year old male, height 5'11, weight 185 pounds, 12% body fat, long legs";
pub const EXAMPLE_CHILD: &str = "3.5 year old girl weighing 37.5 pounds and normal height";
pub const EXAMPLE_MUSCULAR: &str = "29y muscular man 188cm 107kg 9% body fat";
pub const MAX_DESCRIPTION_BYTES: usize = 2048;
pub const MAX_INPUT_BYTES: usize = 1024 * 1024;

pub type Result<T> = std::result::Result<T, Error>;

/// The code classifies the error, the hint contains a possible recovery.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Error {
    pub code: String,
    pub message: String,
    pub hint: String,
}

impl Error {
    pub fn new(code: &str, message: impl Into<String>, hint: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
            hint: hint.into(),
        }
    }

    pub fn json(e: serde_json::Error) -> Self {
        Self::new(
            "invalid_json",
            format!(
                "Invalid JSON at line {}, column {} ({e})",
                e.line(),
                e.column()
            ),
            "Use people schema --json to check the allowed fields and units.",
        )
    }

    pub fn exit_code(&self) -> u8 {
        match self.code.as_str() {
            "io" | "database" | "asset" | "corrupt_record" => 4,
            "already_exists" | "not_found" | "conflict" => 5,
            "cancelled" => 6,
            "infeasible" | "outside_model" | "joint_limit" | "unreachable" => 3,
            "internal" => 70,
            _ => 2,
        }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} [{}]. {}", self.message, self.code, self.hint)
    }
}
impl std::error::Error for Error {}

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn bounded(field: &str, x: f64, min: f64, max: f64) -> Result<f64> {
    if x.is_finite() && (min..=max).contains(&x) {
        Ok(x)
    } else {
        Err(Error::new(
            "out_of_range",
            format!("{field} is outside the supported range"),
            format!("Supply a finite {field} from {min} through {max}."),
        ))
    }
}
