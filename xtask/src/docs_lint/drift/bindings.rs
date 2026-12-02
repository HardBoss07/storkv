//! Drift guards for the Python, TypeScript, C++, and Java bindings.

use std::path::Path;

use super::super::{Diagnostics, label, report};
use super::read_file;
use crate::error::Result;

/// Compare each binding surface with its language guide.
///
/// # Errors
///
/// Returns an error when a source or documentation file cannot be read.
pub(super) fn check(root: &Path, diagnostics: &mut Diagnostics) -> Result<()> {
    check_language(
        root,
        "bindings/python/storkv/__init__.py",
        "docs/storkv-sdk/python.md",
        python_methods,
        "Python binding method",
        diagnostics,
    )?;
    check_language(
        root,
        "bindings/ts/src/index.ts",
        "docs/storkv-sdk/typescript.md",
        typescript_methods,
        "TypeScript binding method",
        diagnostics,
    )?;
    check_language(
        root,
        "bindings/cpp/storkv.hpp",
        "docs/storkv-sdk/cpp.md",
        cpp_methods,
        "C++ binding method",
        diagnostics,
    )?;
    check_language(
        root,
        "bindings/java/storkv/StorkvClient.java",
        "docs/storkv-sdk/java.md",
        java_methods,
        "Java binding method",
        diagnostics,
    )?;
    Ok(())
}

fn check_language(
    root: &Path,
    source_path: &str,
    doc_path: &str,
    extract: impl Fn(&str) -> Vec<String>,
    kind: &str,
    diagnostics: &mut Diagnostics,
) -> Result<()> {
    let source = read_file(root, source_path)?;
    let docs = read_file(root, doc_path)?;
    let mut names = extract(&source);
    names.sort();
    names.dedup();
    let path = root.join(source_path);
    for name in names {
        if !docs.contains(&name) {
            report(
                diagnostics,
                &label(root, &path),
                1,
                "doc-drift",
                format!("{kind} `{name}` is not mentioned in {doc_path}"),
            );
        }
    }
    Ok(())
}

fn python_methods(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            if indent(line) != 4 {
                return None;
            }
            let rest = line.trim_start().strip_prefix("def ")?;
            let name = rest.split_once('(')?.0.trim();
            if name.starts_with('_') || !identifier(name) {
                return None;
            }
            Some(name.to_owned())
        })
        .collect()
}

fn typescript_methods(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            if indent(line) != 2 {
                return None;
            }
            if line.trim_end().ends_with(';') {
                return None;
            }
            let rest = line.trim_start();
            let rest = rest.strip_prefix("static ").unwrap_or(rest);
            let rest = rest.strip_prefix("async ").unwrap_or(rest);
            let name = rest.split_once('(')?.0.trim();
            if !identifier(name) || matches!(name, "constructor" | "raw") {
                return None;
            }
            Some(name.to_owned())
        })
        .collect()
}

fn cpp_methods(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            if indent(line) != 4 {
                return None;
            }
            let (head, _) = line.trim_start().split_once('(')?;
            if head.contains('=') {
                return None;
            }
            let name = head.split_whitespace().last()?;
            if !identifier(name)
                || name.starts_with("storkv_")
                || matches!(
                    name,
                    "Watch"
                        | "Scope"
                        | "Transaction"
                        | "Pool"
                        | "bool"
                        | "require"
                        | "reset"
                        | "raw"
                )
            {
                return None;
            }
            Some(name.to_owned())
        })
        .collect()
}

fn java_methods(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            let indentation = indent(line);
            if indentation != 4 && indentation != 8 {
                return None;
            }
            let rest = line.trim_start().strip_prefix("public ")?;
            let rest = rest.strip_prefix("static ").unwrap_or(rest);
            let head = rest.split_once('(')?.0.trim();
            let name = head.split_whitespace().last()?;
            let starts_lower = name
                .chars()
                .next()
                .is_some_and(|first| first.is_ascii_lowercase());
            (identifier(name) && starts_lower && name != "callbackType").then(|| name.to_owned())
        })
        .collect()
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn identifier(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
}

#[cfg(test)]
mod tests {
    use super::{cpp_methods, java_methods, python_methods, typescript_methods};

    #[test]
    fn extracts_python_methods() {
        let source = "class Scope:\n    def get(self):\n        pass\n    def _hidden(self):\n";
        assert_eq!(python_methods(source), ["get"]);
    }

    #[test]
    fn extracts_typescript_methods() {
        let source =
            "export class Pool {\n  static connect(uri: string) {}\n  raw() {}\n  close() {}\n}\n";
        assert_eq!(typescript_methods(source), ["connect", "close"]);
    }

    #[test]
    fn extracts_cpp_methods() {
        let source = "class Scope {\n    void put(int value) {}\n    void reset() {}\n};\n";
        assert_eq!(cpp_methods(source), ["put"]);
    }

    #[test]
    fn extracts_java_methods() {
        let source =
            "class Scope {\n    public void put(int value) {}\n    private void hidden() {}\n}\n";
        assert_eq!(java_methods(source), ["put"]);
    }
}
