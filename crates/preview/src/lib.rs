//! Shared local sheet loading: the bounded reads of a sprite sheet's
//! metadata and image.
#![cfg(feature = "sprite-sheets")]
pub(crate) mod text;
use std::{fs::File, io::Read, path::Path};

/// Read an input subject to the caller's byte limit.
///
/// # Errors
/// Returns an error for unreadable or oversized files.
pub fn read(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(limit.saturating_add(1)).read_to_end(&mut bytes))
        .map_err(|error| format!("{} {error}", path.display()))?;
    if u64::try_from(bytes.len())
        .ok()
        .is_none_or(|length| length > limit)
    {
        return Err(text::LIMIT.into());
    }
    Ok(bytes)
}
/// Metadata extension: the sheet files of `assets/sheets`.
pub const METADATA: &str = "json";
/// Image extension.
pub const IMAGE: &str = "png";
/// Maximum metadata bytes.
pub const MAX_METADATA: u64 = 262_144;
/// Maximum image bytes.
pub const MAX_IMAGE: u64 = 268_435_456;
/// Player atlas name.
pub const SKINS: &str = "skins";
