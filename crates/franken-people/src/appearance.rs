//! Presentation is separate from the measured body and does not change physical identity.
use crate::Body;
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Hair {
    #[default]
    Auto,
    Crop,
    Bob,
    Ponytail,
    Coils,
    None,
}

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Light,
    #[default]
    Warm,
    Brown,
    Deep,
}
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub hair: Hair,
    pub tone: Tone,
}

impl Body {
    pub fn with_appearance(mut self, style: Appearance) -> Self {
        self.appearance = style;
        self
    }
    pub fn appearance(&self) -> Appearance {
        self.appearance
    }
}
