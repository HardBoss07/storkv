//! Drift guards for the C ABI and the Rust SDK.

use std::path::Path;

use super::super::{Diagnostics, label, report};
use super::{read_file, rust_files};
use crate::error::Result;

const FFI_DIR: &str = "crates/storkv-ffi/src";
const SDK_DIR: &str = "crates/storkv-sdk/src";

/// Compare the C ABI and Rust SDK surface with their guides.
///
/// # Errors
///
/// Returns an error when a source or documentation file cannot be read.
pub(super) fn check(root: &Path, diagnostics: &mut Diagnostics) -> Result<()> {
    let ffi_docs = read_file(root, "docs/reference/ffi-c-abi.md")?;
    let c_docs = read_file(root, "docs/storkv-sdk/c.md")?;
    let rust_docs = read_file(root, "docs/storkv-sdk/rust.md")?;

    let ffi = collect(root, FFI_DIR, ffi_symbols)?;
    verify(root, FFI_DIR, &ffi, &ffi_docs, "C ABI symbol", diagnostics);
    let tx: Vec<String> = ffi
        .iter()
        .filter(|name| name.starts_with("storkv_client_") || name.starts_with("storkv_tx_"))
        .cloned()
        .collect();
    verify(
        root,
        FFI_DIR,
        &tx,
        &c_docs,
        "C ABI transaction",
        diagnostics,
    );

    let methods = collect(root, SDK_DIR, rust_sdk_methods)?;
    verify(
        root,
        SDK_DIR,
        &methods,
        &rust_docs,
        "Rust SDK method",
        diagnostics,
    );
    Ok(())
}

/// Read every Rust file in one directory and run the extractor.
fn collect(
    root: &Path,
    relative: &str,
    extract: impl Fn(&str) -> Vec<String>,
) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for path in rust_files(root, relative)? {
        names.extend(extract(&std::fs::read_to_string(path)?));
    }
    names.sort();
    names.dedup();
    Ok(names)
}

/// Report every extracted name that the documentation misses.
fn verify(
    root: &Path,
    relative: &str,
    names: &[String],
    docs: &str,
    kind: &str,
    diagnostics: &mut Diagnostics,
) {
    let path = root.join(relative);
    for name in names {
        if !docs.contains(name) {
            report(
                diagnostics,
                &label(root, &path),
                1,
                "doc-drift",
                format!("{kind} `{name}` is not mentioned in the documentation"),
            );
        }
    }
}

fn ffi_symbols(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            let rest = line.split_once("extern \"C\" fn ")?.1;
            let name: String = rest
                .chars()
                .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
                .collect();
            name.starts_with("storkv_").then_some(name)
        })
        .collect()
}

fn rust_sdk_methods(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("pub async fn ")?;
            let name: String = rest
                .chars()
                .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
                .collect();
            if name.is_empty() || name == "new" || name.starts_with("from_") {
                return None;
            }
            Some(name)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{ffi_symbols, rust_sdk_methods};

    #[test]
    fn extracts_c_symbols() {
        let source = "pub unsafe extern \"C\" fn storkv_put(\n    scope: *mut Handle,\n) {\n}\n";
        assert_eq!(ffi_symbols(source), ["storkv_put"]);
    }

    #[test]
    fn ignores_non_storkv_externs() {
        let source = "pub extern \"C\" fn other() {}\n";
        assert_eq!(ffi_symbols(source), Vec::<String>::new());
    }

    #[test]
    fn extracts_rust_async_methods() {
        let source = "impl Scope {\n    pub async fn put(&self) {}\n    pub async fn new() {}\n}\n";
        assert_eq!(rust_sdk_methods(source), ["put"]);
    }
}
