//! A note inside a finished GLB file.
use crate::{Error, Result};
use serde_json::{Value, json};

/// Write a note into `asset.extras.note` of a GLB from this crate, so that it stays with the
/// file. A simulated fall says there what it does not claim.
pub fn annotate(glb: &[u8], note: &str) -> Result<Vec<u8>> {
    let broken = || {
        Error::new(
            "invalid_format",
            "This is not a complete GLB file from FrankenPeople",
            "Annotate the bytes that an export returned.",
        )
    };
    let word = |i: usize| {
        let bytes = glb.get(i..i + 4).ok_or_else(broken)?;
        Ok::<_, Error>(u32::from_le_bytes(bytes.try_into().expect("four bytes")) as usize)
    };
    if !glb.starts_with(b"glTF") || word(8)? != glb.len() {
        return Err(broken());
    }
    // Twelve bytes of header, then the length, kind and text of the document.
    let size = word(12)?;
    let text = glb.get(20..20 + size).ok_or_else(broken)?;
    let mut doc: Value = serde_json::from_slice(text).map_err(|_| broken())?;
    doc["asset"]["extras"]["note"] = json!(note);
    let mut text = serde_json::to_vec(&doc).map_err(Error::json)?;
    text.resize(text.len().next_multiple_of(4), b' ');
    let rest = &glb[20 + size..];
    let length = |n: usize| {
        u32::try_from(n).map(u32::to_le_bytes).map_err(|_| {
            Error::new(
                "too_large",
                "glTF exceeds the GLB size limit",
                "Export a smaller clip.",
            )
        })
    };
    let mut out = glb[..8].to_vec();
    out.extend(length(20 + text.len() + rest.len())?);
    out.extend(length(text.len())?);
    out.extend_from_slice(&glb[16..20]);
    out.extend(text);
    out.extend_from_slice(rest);
    Ok(out)
}
