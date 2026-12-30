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
/// Whether the nipples, areolae, external genitals and pubic hair of a person show. They show by
/// default. Hidden, the skin there is smooth, for a picture that needs it.
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Adult {
    #[default]
    Shown,
    Hidden,
}

impl Adult {
    fn shown(&self) -> bool {
        *self == Self::Shown
    }
}

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub hair: Hair,
    pub tone: Tone,
    /// Left out of documents while shown, so that they read as before.
    #[serde(skip_serializing_if = "Adult::shown")]
    pub adult: Adult,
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn documents_name_the_adult_surfaces_only_when_hidden() {
        let shown = serde_json::to_value(Appearance::default()).unwrap();
        assert_eq!(shown, json!({"hair": "auto", "tone": "warm"}));
        let hidden: Appearance = serde_json::from_value(json!({"adult": "hidden"})).unwrap();
        assert_eq!(hidden.adult, Adult::Hidden);
        assert_eq!(serde_json::to_value(hidden).unwrap()["adult"], "hidden");
        assert!(serde_json::from_value::<Appearance>(json!({"adult": "covered"})).is_err());
    }
}
