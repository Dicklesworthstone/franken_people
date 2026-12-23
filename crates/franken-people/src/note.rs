//! A note inside a finished GLB file.
use crate::{Error, MAX_NOTE_BYTES, Result};
use serde_json::{Value, json};

/// Write a note into `asset.extras.note` of a GLB from this crate, so that it stays with the
/// file. A simulated fall says there what it does not claim.
pub fn annotate(glb: &[u8], note: &str) -> Result<Vec<u8>> {
    if note.len() > MAX_NOTE_BYTES {
        return Err(Error::new(
            "invalid_clip",
            format!("The note exceeds {MAX_NOTE_BYTES} UTF-8 bytes"),
            "Shorten the note.",
        ));
    }
    let broken = || {
        Error::new(
            "invalid_format",
            "This is not a complete GLB file from FrankenPeople",
            "Annotate the bytes that an export returned.",
        )
    };
    let word = |i: usize| {
        let bytes = glb.get(i..).and_then(|s| s.get(..4)).ok_or_else(broken)?;
        Ok::<_, Error>(u32::from_le_bytes(bytes.try_into().expect("four bytes")) as usize)
    };
    if !glb.starts_with(b"glTF")
        || word(4)? != 2
        || word(8)? != glb.len()
        || glb.get(16..20) != Some(b"JSON")
    {
        return Err(broken());
    }
    // Twelve bytes of header, then the length, kind and text of the document.
    let size = word(12)?;
    let end = 20usize.checked_add(size).ok_or_else(broken)?;
    let text = glb.get(20..end).ok_or_else(broken)?;
    let rest = &glb[end..];
    if !size.is_multiple_of(4) || rest.get(4..8) != Some(b"BIN\0") || word(end)? != rest.len() - 8 {
        return Err(broken());
    }
    let mut doc: Value = serde_json::from_slice(text).map_err(|_| broken())?;
    let fields = doc
        .pointer_mut("/asset/extras")
        .and_then(Value::as_object_mut)
        .ok_or_else(broken)?;
    if let Some(old) = fields.get("note") {
        if old.as_str() != Some(note) {
            return Err(Error::new(
                "invalid_clip",
                "The file already carries a different note",
                "Keep the original limitation with its clip.",
            ));
        }
        return Ok(glb.to_vec());
    }
    fields.insert("note".into(), json!(note));
    let mut text = serde_json::to_vec(&doc).map_err(Error::json)?;
    text.resize(text.len().next_multiple_of(4), b' ');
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
    let total = text.len().checked_add(20 + rest.len()).ok_or_else(broken)?;
    out.extend(length(total)?);
    out.extend(length(text.len())?);
    out.extend_from_slice(&glb[16..20]);
    out.extend(text);
    out.extend_from_slice(rest);
    Ok(out)
}
