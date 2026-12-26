//! Which sources the running program was built from. Only a binary knows its commit. It says so
//! once at its start, and every export carries it from then on.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

/// A commit, and whether files that went into the program differed from it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub revision: String,
    /// `None` if the program was built without Git.
    pub changed: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program {
    pub version: String,
    pub target: String,
    #[serde(flatten)]
    pub source: Source,
    /// Projects whose crates were compiled from the folders beside this one.
    pub beside: BTreeMap<String, Source>,
}

static PROGRAM: OnceLock<Program> = OnceLock::new();

/// Tell the library what its binary was built from, as the build script wrote it. The first call
/// counts.
pub fn built_from(text: &str) -> Result<&'static Program> {
    let program = serde_json::from_str(text).map_err(Error::json)?;
    Ok(PROGRAM.get_or_init(|| program))
}

/// What the running program was built from. A binary that never said so is unknown.
pub fn program() -> &'static Program {
    PROGRAM.get_or_init(|| Program {
        version: env!("CARGO_PKG_VERSION").into(),
        target: "unknown".into(),
        source: Source {
            revision: "unknown".into(),
            changed: None,
        },
        beside: BTreeMap::new(),
    })
}

impl Source {
    /// Twelve digits of the commit, with a plus sign if files had changed.
    pub fn short(&self) -> String {
        let digits = self.revision.get(..12).unwrap_or(&self.revision);
        let mark = if self.changed == Some(true) { "+" } else { "" };
        format!("{digits}{mark}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = r#"{"version":"0.1.0","target":"t","revision":"0123456789abcdef0123456789abcdef01234567","changed":true,"beside":{"near":{"revision":"unknown","changed":null}}}"#;

    #[test]
    fn a_source_reads_back_and_is_short() {
        let program: Program = serde_json::from_str(TEXT).unwrap();
        assert_eq!(program.source.short(), "0123456789ab+");
        assert_eq!(program.beside["near"].short(), "unknown");
        let again = serde_json::to_string(&program).unwrap();
        assert_eq!(serde_json::from_str::<Program>(&again).unwrap(), program);
        assert!(built_from("{}").is_err());
    }
}
