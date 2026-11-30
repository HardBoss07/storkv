//! Backup manifest path helpers.
use std::path::{Path, PathBuf};

use crate::error::{Result, StorkvError};

/// Join path components with `/` for a manifest entry.
pub(in crate::backup) fn manifest_path_string(relative_path: &Path) -> String {
    relative_path
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/")
}

/// Convert a manifest path to a confined relative path.
///
/// The function rejects absolute paths, drive prefixes, and `..` segments.
///
/// # Errors
///
/// Returns `StorkvError::BackupCorruption` when the path can escape the
/// backup generation directory.
pub(in crate::backup) fn manifest_relative_path(value: &str) -> Result<PathBuf> {
    if value.is_empty()
        || value.starts_with('/')
        || value.starts_with('\\')
        || value.contains(':')
        || value.chars().any(char::is_control)
    {
        return Err(invalid_path(
            value,
            "path is absolute, empty, or has control characters",
        ));
    }
    let mut path = PathBuf::new();
    for segment in value.split(['/', '\\']) {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(invalid_path(value, "path contains a parent segment"));
        }
        if is_reserved_device_name(segment) {
            return Err(invalid_path(value, "path contains a reserved device name"));
        }
        path.push(segment);
    }
    if path.as_os_str().is_empty() {
        return Err(invalid_path(value, "path has no segment"));
    }
    Ok(path)
}

/// Return the directory of a generation inside the backup root.
///
/// # Errors
///
/// Returns `StorkvError::BackupCorruption` when the identifier is unsafe.
pub(in crate::backup) fn generation_directory(root: &Path, generation_id: &str) -> Result<PathBuf> {
    validate_generation_id(generation_id)?;
    Ok(root.join("generations").join(generation_id))
}

/// Return the staging directory of a generation inside the backup root.
///
/// # Errors
///
/// Returns `StorkvError::BackupCorruption` when the identifier is unsafe.
pub(in crate::backup) fn staging_directory(root: &Path, generation_id: &str) -> Result<PathBuf> {
    validate_generation_id(generation_id)?;
    Ok(root.join(".tmp").join(generation_id))
}

/// Reject a generation identifier that can escape a directory.
///
/// # Errors
///
/// Returns `StorkvError::BackupCorruption` when the identifier is empty or
/// contains a separator, a drive prefix, or a parent segment.
pub(in crate::backup) fn validate_generation_id(generation_id: &str) -> Result<()> {
    let unsafe_characters = generation_id
        .chars()
        .any(|character| matches!(character, '/' | '\\' | ':') || character.is_control());
    if generation_id.is_empty()
        || generation_id == "."
        || generation_id == ".."
        || unsafe_characters
        || is_reserved_device_name(generation_id)
    {
        return Err(invalid_path(generation_id, "invalid generation identifier"));
    }
    Ok(())
}

/// Return true for a Windows reserved device name such as `CON` or `COM1`.
fn is_reserved_device_name(segment: &str) -> bool {
    let stem = segment.split('.').next().unwrap_or("");
    let stem = stem.trim_end_matches([' ', '.']);
    let upper = stem.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    if upper.len() == 4 {
        let bytes = upper.as_bytes();
        let reserved_prefix = &bytes[..3] == b"COM" || &bytes[..3] == b"LPT";
        return reserved_prefix && (b'1'..=b'9').contains(&bytes[3]);
    }
    false
}

fn invalid_path(path: &str, detail: &str) -> StorkvError {
    StorkvError::BackupCorruption {
        path: path.to_owned(),
        detail: detail.to_owned(),
    }
}

/// Build a new full generation identifier.
pub(in crate::backup) fn new_generation_id(timestamp_ms: u64, sequence: u64) -> String {
    format!("full-{timestamp_ms}-{sequence:020}")
}

/// Build a new WAL generation identifier.
pub(in crate::backup) fn new_wal_generation_id(segment_number: u64) -> String {
    format!("wal-{segment_number:020}")
}

/// Return the current Unix epoch time in milliseconds.
pub(in crate::backup) fn now_timestamp_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or_default(|duration| duration.as_millis() as u64)
}
