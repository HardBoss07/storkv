//! Code-to-documentation drift guards.

use std::path::{Path, PathBuf};

use super::{Diagnostics, label, report};
use crate::error::Result;

/// Compare the documented surface with the code definitions.
///
/// # Errors
///
/// Returns an error when a source or documentation file cannot be read.
pub(super) fn check(root: &Path, files: &[PathBuf], diagnostics: &mut Diagnostics) -> Result<()> {
    let mut docs = String::new();
    for path in files {
        docs.push_str(&std::fs::read_to_string(path)?);
        docs.push('\n');
    }

    let options_path = root.join("crates/storkv-core/src/options.rs");
    let options = std::fs::read_to_string(&options_path)?;
    for field in db_options_fields(&options) {
        if !docs.contains(&field) {
            report(
                diagnostics,
                &label(root, &options_path),
                1,
                "doc-drift",
                format!("DbOptions::{field} is not mentioned in the documentation"),
            );
        }
    }

    let http_path = root.join("crates/storkv-server/src/transports/http.rs");
    let http = std::fs::read_to_string(&http_path)?;
    for route in v1_routes(&http) {
        if !docs.contains(&route) {
            report(
                diagnostics,
                &label(root, &http_path),
                1,
                "doc-drift",
                format!("route {route} is not mentioned in the documentation"),
            );
        }
    }
    Ok(())
}

fn db_options_fields(source: &str) -> Vec<String> {
    let Some((_, remainder)) = source.split_once("pub struct DbOptions {") else {
        return Vec::new();
    };
    let block = remainder
        .split_once("\n}")
        .map_or(remainder, |(block, _)| block);
    block
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let field = line.strip_prefix("pub ")?;
            let (name, _) = field.split_once(':')?;
            Some(name.trim().to_owned())
        })
        .collect()
}

fn v1_routes(source: &str) -> Vec<String> {
    let mut routes = Vec::new();
    let mut rest = source;
    while let Some(position) = rest.find("\"/v1/") {
        let after = &rest[position + 1..];
        let Some(end) = after.find('"') else {
            break;
        };
        routes.push(after[..end].to_owned());
        rest = &after[end..];
    }
    routes.sort();
    routes.dedup();
    routes
}

#[cfg(test)]
mod tests {
    use super::{db_options_fields, v1_routes};

    #[test]
    fn extracts_option_fields() {
        let source = "pub struct DbOptions {\n    /// docs\n    pub first: usize,\n    pub second: bool,\n}\n";
        assert_eq!(db_options_fields(source), ["first", "second"]);
    }

    #[test]
    fn extracts_v1_routes() {
        let source = r#".route("/v1/health", get(health))"#;
        assert_eq!(v1_routes(source), ["/v1/health"]);
    }
}
