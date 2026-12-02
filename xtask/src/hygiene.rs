//! Workspace layout and hygiene checks.
//!
//! The checker enforces the structural rules from `AGENTS.md`: no inline
//! `#[cfg(test)]` modules, a 250-line cap on Rust files, no `mod.rs` files, and
//! no panicking calls in library source.

use std::path::{Path, PathBuf};

use crate::error::{Result, XtaskError};

/// Run the workspace hygiene checks and print each violation.
///
/// # Errors
///
/// Returns an error when the walk fails or when the check finds a violation.
pub fn check(root: &Path) -> Result<()> {
    let violations = violations(root)?;
    if violations.is_empty() {
        println!("check-layout: no violations");
        return Ok(());
    }
    for violation in &violations {
        println!("{violation}");
    }
    Err(XtaskError::Layout(format!(
        "{} workspace hygiene violation(s) found",
        violations.len()
    )))
}

/// Collect every hygiene violation under the `xtask/`, `crates/`, and `tests/`
/// trees.
///
/// # Errors
///
/// Returns an error when the walk fails or when a file cannot be read.
pub fn violations(root: &Path) -> Result<Vec<String>> {
    let mut violations = Vec::new();
    let mut files = Vec::new();
    collect_rust_files(&root.join("xtask"), &mut files)?;
    collect_rust_files(&root.join("crates"), &mut files)?;
    collect_rust_files(&root.join("tests"), &mut files)?;
    files.sort();
    for path in files {
        let relative = label(root, &path);
        if path.file_name().is_some_and(|name| name == "mod.rs") {
            violations.push(format!("{relative}: mod-rs: use a named module file"));
        }
        let source = std::fs::read_to_string(&path)?;
        let lines = source.lines().count();
        if lines > 250 {
            violations.push(format!(
                "{relative}: file-length: {lines} lines exceed the 250-line cap"
            ));
        }
        if is_source_file(root, &path) && source.lines().any(has_test_cfg) {
            violations.push(format!(
                "{relative}: cfg-test-in-src: move the tests to tests/"
            ));
        }
        if is_library_source(root, &path) {
            for (index, code) in source.lines().enumerate() {
                if let Some(call) = panicking_call(code) {
                    violations.push(format!(
                        "{relative}:{}: panic-call: `{call}` in library source",
                        index + 1
                    ));
                }
            }
        }
    }
    Ok(violations)
}

fn collect_rust_files(directory: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    if !directory.is_dir() {
        return Ok(());
    }
    let mut builder = ignore::WalkBuilder::new(directory);
    builder.standard_filters(false);
    builder.filter_entry(|entry| entry.file_name() != "target");
    for entry in builder.build() {
        let entry = entry.map_err(|error| XtaskError::Io(std::io::Error::other(error)))?;
        if entry.path().extension().is_some_and(|ext| ext == "rs") {
            files.push(entry.path().to_path_buf());
        }
    }
    Ok(())
}

fn label(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).map_or_else(
        |_| path.to_string_lossy().into_owned(),
        |relative| {
            relative
                .components()
                .map(|component| component.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
        },
    )
}

fn is_source_file(root: &Path, path: &Path) -> bool {
    under(path, &root.join("xtask").join("src"))
        || (path.starts_with(root.join("crates"))
            && path
                .components()
                .any(|component| component.as_os_str() == "src"))
}

fn is_library_source(root: &Path, path: &Path) -> bool {
    const LIBRARIES: [&str; 5] = [
        "storkv-core",
        "storkv-proto",
        "storkv-client",
        "storkv-sdk",
        "storkv-ffi",
    ];
    LIBRARIES
        .iter()
        .any(|name| under(path, &root.join("crates").join(name).join("src")))
}

fn under(path: &Path, directory: &Path) -> bool {
    path.starts_with(directory)
}

/// Return true for a line that enables a test-only `#[cfg(...)]` attribute.
fn has_test_cfg(line: &str) -> bool {
    let code = strip_literals(line);
    code.contains("#[cfg(") && code.contains("test")
}

/// Return the panicking call in one line of source, outside comments and string
/// literals.
fn panicking_call(line: &str) -> Option<&'static str> {
    let code = strip_literals(line);
    [".unwrap()", ".expect(", "panic!("]
        .into_iter()
        .find(|call| code.contains(call))
}

/// Remove comments and string or character literal contents from one line.
fn strip_literals(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut output = String::with_capacity(line.len());
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
            break;
        }
        if byte == b'"' {
            index = skip_literal(bytes, index);
            continue;
        }
        if byte == b'\''
            && (bytes.get(index + 1) == Some(&b'\\') || bytes.get(index + 2) == Some(&b'\''))
        {
            index = skip_literal(bytes, index);
            continue;
        }
        output.push(char::from(byte));
        index += 1;
    }
    output
}

const fn skip_literal(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut index = start + 1;
    while index < bytes.len() {
        if bytes[index] == b'\\' {
            index += 2;
            continue;
        }
        if bytes[index] == quote {
            return index + 1;
        }
        index += 1;
    }
    index
}
