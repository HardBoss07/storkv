//! Drift guard for REST JSON response and request fields.

use std::path::Path;

use super::super::{Diagnostics, label, report};
use super::{read_file, rust_files};
use crate::error::Result;

const HTTP_DIR: &str = "crates/storkv-server/src/transports/http";
const DOC: &str = "docs/reference/http-and-rpc-api.md";

/// Compare the REST JSON fields with the HTTP reference.
///
/// # Errors
///
/// Returns an error when a source or documentation file cannot be read.
pub(super) fn check(root: &Path, diagnostics: &mut Diagnostics) -> Result<()> {
    let docs = read_file(root, DOC)?;
    let mut fields = Vec::new();
    for path in rust_files(root, HTTP_DIR)? {
        let source = std::fs::read_to_string(path)?;
        fields.extend(fields_of(&source));
    }
    fields.sort();
    fields.dedup();

    let path = root.join(HTTP_DIR);
    for name in fields {
        if !docs.contains(&name) {
            report(
                diagnostics,
                &label(root, &path),
                1,
                "doc-drift",
                format!("JSON field `{name}` is not mentioned in {DOC}"),
            );
        }
    }
    Ok(())
}

/// Return every JSON response key and quoted request field in one source file.
fn fields_of(source: &str) -> Vec<String> {
    response_keys(source)
        .into_iter()
        .chain(request_fields(source))
        .collect()
}

/// Return every `"name":` object key.
fn response_keys(source: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut rest = source;
    while let Some(position) = rest.find('"') {
        let after = &rest[position + 1..];
        let count = after
            .chars()
            .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
            .count();
        let name = &after[..count];
        let tail = after[count..].trim_start();
        if !name.is_empty() && tail.starts_with("\":") {
            keys.push(name.to_owned());
        }
        rest = &after[count.min(after.len())..];
    }
    keys
}

/// Return every literal name passed to `.get("name")`.
fn request_fields(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = source;
    while let Some(position) = rest.find(".get(\"") {
        let after = &rest[position + 6..];
        let Some(end) = after.find('"') else {
            break;
        };
        let name = &after[..end];
        if !name.is_empty()
            && name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_')
        {
            names.push(name.to_owned());
        }
        rest = &after[end..];
    }
    names
}

#[cfg(test)]
mod tests {
    use super::{request_fields, response_keys};

    #[test]
    fn extracts_response_keys() {
        let source = "json!({\"found\": true, \"value_b64\": encode_base64(&bytes)})\n";
        assert_eq!(response_keys(source), ["found", "value_b64"]);
    }

    #[test]
    fn ignores_string_values() {
        let source = "json!(\"kind\": \"put\")\n";
        assert_eq!(response_keys(source), ["kind"]);
    }

    #[test]
    fn extracts_request_fields() {
        let source = "parsed.get(\"dest_dir\").and_then(Value::as_str);\nquery.get(name);\n";
        assert_eq!(request_fields(source), ["dest_dir"]);
    }
}
