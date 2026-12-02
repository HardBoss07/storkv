//! Rustdoc prose checks for the `crates/` tree.
//!
//! The checker reads every Rust source file with `grep-searcher`. It keeps the
//! `///` and `//!` lines and sends the stripped text to the shared prose rules.

use std::path::{Path, PathBuf};

use grep_searcher::{Searcher, sinks::UTF8};

use super::prose::{self, Rules};
use super::{Diagnostics, label};
use crate::error::{Result, XtaskError};

/// Collect every Rust source file under `crates/`.
///
/// # Errors
///
/// Returns an error when the walk fails.
pub(super) fn files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut builder = ignore::WalkBuilder::new(root.join("crates"));
    builder.standard_filters(false);
    for entry in builder.build() {
        let entry = entry.map_err(|error| XtaskError::Io(std::io::Error::other(error)))?;
        if entry.path().extension().is_some_and(|ext| ext == "rs") {
            files.push(entry.path().to_path_buf());
        }
    }
    files.sort();
    Ok(files)
}

/// Check the Rustdoc comments in one Rust source file.
///
/// # Errors
///
/// Returns an error when the file cannot be scanned.
pub(super) fn check(
    root: &Path,
    path: &Path,
    rules: &Rules,
    diagnostics: &mut Diagnostics,
) -> Result<()> {
    let file = label(root, path);
    let mut searcher = Searcher::new();
    let mut in_fence = false;
    let mut in_doc = false;
    searcher
        .search_path(
            rules.line_start(),
            path,
            UTF8(|line_number, line| {
                let text = line.trim_end_matches(['\n', '\r']);
                let Some(doc) = doc_text(text) else {
                    in_doc = false;
                    in_fence = false;
                    return Ok(true);
                };
                if !in_doc {
                    in_doc = true;
                    in_fence = false;
                }
                if doc.contains("include_str!") {
                    return Ok(true);
                }
                let trimmed = doc.trim_start();
                if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                    in_fence = !in_fence;
                    return Ok(true);
                }
                if in_fence {
                    return Ok(true);
                }
                let skip = is_section_header(trimmed);
                let mut unused = false;
                prose::check_line(
                    doc,
                    line_number as usize,
                    &file,
                    rules,
                    &mut unused,
                    skip,
                    diagnostics,
                );
                Ok(true)
            }),
        )
        .map_err(|error| {
            XtaskError::Io(std::io::Error::other(format!(
                "{}: {error}",
                path.display()
            )))
        })?;
    Ok(())
}

/// Return the text after a `///` or `//!` prefix.
fn doc_text(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if trimmed.starts_with("////") {
        return None;
    }
    let rest = trimmed
        .strip_prefix("///")
        .or_else(|| trimmed.strip_prefix("//!"))?;
    Some(rest.strip_prefix(' ').unwrap_or(rest))
}

/// Return true for the standard Rustdoc section headings.
fn is_section_header(text: &str) -> bool {
    let Some(heading) = text.strip_prefix('#') else {
        return false;
    };
    matches!(heading.trim(), "Examples" | "Errors" | "Panics" | "Safety")
}

#[cfg(test)]
mod tests {
    use super::{doc_text, is_section_header};

    #[test]
    fn strips_doc_prefixes() {
        assert_eq!(doc_text("    /// text"), Some("text"));
        assert_eq!(doc_text("//! inner"), Some("inner"));
        assert_eq!(doc_text("//// plain comment"), None);
        assert_eq!(doc_text("let x = 1;"), None);
    }

    #[test]
    fn detects_section_headers() {
        assert!(is_section_header("# Errors"));
        assert!(!is_section_header("# Example"));
    }
}
