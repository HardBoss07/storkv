//! Drift guard for the native protocol request opcodes.

use std::path::Path;

use super::super::{Diagnostics, label, report};
use super::read_file;
use crate::error::Result;

const SOURCE: &str = "crates/storkv-proto/src/request/types/enum_def.rs";
const REFERENCE: &str = "docs/reference/native-protocol.md";

/// Check that every native `Request` variant appears in the reference.
///
/// # Errors
///
/// Returns an error when a source file cannot be read.
pub(super) fn check(root: &Path, diagnostics: &mut Diagnostics) -> Result<()> {
    let source = read_file(root, SOURCE)?;
    let reference = read_file(root, REFERENCE)?;
    let path = root.join(SOURCE);
    for name in request_variants(&source) {
        if !reference.contains(&name) {
            report(
                diagnostics,
                &label(root, &path),
                1,
                "doc-drift",
                format!("Request `{name}` is not documented in {REFERENCE}"),
            );
        }
    }
    Ok(())
}

/// Return every variant name of the `Request` enum.
#[doc(hidden)]
pub fn request_variants(source: &str) -> Vec<String> {
    let Some((_, remainder)) = source.split_once("pub enum Request {") else {
        return Vec::new();
    };
    let block = remainder
        .split_once("\n}")
        .map_or(remainder, |(block, _)| block);
    block
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with("///") || line.starts_with("#[") {
                return None;
            }
            let name = line
                .split(|character: char| !character.is_ascii_alphanumeric() && character != '_')
                .next()?;
            let mut characters = name.chars();
            let first = characters.next()?;
            (first.is_ascii_uppercase()
                && characters.all(|c| c.is_ascii_alphanumeric() || c == '_'))
            .then(|| name.to_owned())
        })
        .collect()
}
