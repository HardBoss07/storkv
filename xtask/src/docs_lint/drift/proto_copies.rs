//! Drift guard for the proto copies that ship inside published crates.

use std::path::Path;

use super::super::{Diagnostics, label, report};
use super::read_file;
use crate::error::Result;

const SOURCE: &str = "proto/storkv/v1/storkv.proto";
const COPIES: [&str; 2] = [
    "crates/storkv-client/proto/storkv/v1/storkv.proto",
    "crates/storkv-server/proto/storkv/v1/storkv.proto",
];

/// Check that each vendored proto copy matches the canonical proto file.
///
/// # Errors
///
/// Returns an error when a proto file cannot be read.
pub(super) fn check(root: &Path, diagnostics: &mut Diagnostics) -> Result<()> {
    let source = read_file(root, SOURCE)?;
    for copy in COPIES {
        if read_file(root, copy)? != source {
            report(
                diagnostics,
                &label(root, &root.join(copy)),
                1,
                "proto-drift",
                format!("copy differs from {SOURCE}"),
            );
        }
    }
    Ok(())
}
