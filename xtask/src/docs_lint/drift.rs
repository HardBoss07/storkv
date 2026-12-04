//! Code-to-documentation drift guards.

use std::path::{Path, PathBuf};

use super::Diagnostics;
use crate::error::Result;

#[doc(hidden)]
pub mod bindings;
#[doc(hidden)]
pub mod cli_reverse;
#[doc(hidden)]
pub mod config_api;
#[doc(hidden)]
pub mod http_json;
#[doc(hidden)]
pub mod native_protocol;
#[doc(hidden)]
pub mod proto_copies;
#[doc(hidden)]
pub mod sdk_ffi;

/// Compare the documented surface with the code definitions.
///
/// # Errors
///
/// Returns an error when a source or documentation file cannot be read.
pub(super) fn check(root: &Path, files: &[PathBuf], diagnostics: &mut Diagnostics) -> Result<()> {
    let docs = read_docs(files)?;
    config_api::check(root, &docs, diagnostics)?;
    sdk_ffi::check(root, diagnostics)?;
    bindings::check(root, diagnostics)?;
    cli_reverse::check(root, files, diagnostics)?;
    http_json::check(root, diagnostics)?;
    native_protocol::check(root, diagnostics)?;
    proto_copies::check(root, diagnostics)?;
    Ok(())
}

/// Return the concatenated text of every documentation file.
fn read_docs(files: &[PathBuf]) -> Result<String> {
    let mut docs = String::new();
    for path in files {
        docs.push_str(&read_text(path)?);
        docs.push('\n');
    }
    Ok(docs)
}

/// Read one file relative to the workspace root.
fn read_file(root: &Path, relative: &str) -> Result<String> {
    read_text(&root.join(relative))
}

fn read_text(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|error| {
        crate::error::XtaskError::Io(std::io::Error::new(
            error.kind(),
            format!("{}: {error}", path.display()),
        ))
    })
}

/// Collect every Rust source file under a workspace directory.
fn rust_files(root: &Path, relative: &str) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut builder = ignore::WalkBuilder::new(root.join(relative));
    builder.standard_filters(false);
    for entry in builder.build() {
        let entry =
            entry.map_err(|error| crate::error::XtaskError::Io(std::io::Error::other(error)))?;
        if entry.path().extension().is_some_and(|ext| ext == "rs") {
            files.push(entry.path().to_path_buf());
        }
    }
    files.sort();
    Ok(files)
}
