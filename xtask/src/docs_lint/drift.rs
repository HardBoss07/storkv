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
    check_file(
        root,
        "crates/storkv-core/src/options.rs",
        diagnostics,
        db_options_fields,
        &docs,
        "DbOptions field",
    )?;
    check_file(
        root,
        "crates/storkv-server/src/transports/http.rs",
        diagnostics,
        v1_routes,
        &docs,
        "route",
    )?;
    check_file(
        root,
        "crates/storkv-server/src/bin/storkvd/args.rs",
        diagnostics,
        cli_flags,
        &docs,
        "CLI flag",
    )?;
    check_file(
        root,
        "proto/storkv/v1/storkv.proto",
        diagnostics,
        rpc_names,
        &docs,
        "gRPC RPC",
    )?;
    check_file(
        root,
        "storkv.example.toml",
        diagnostics,
        toml_keys,
        &docs,
        "TOML key",
    )?;
    Ok(())
}

/// Run one extractor and report every name that the documentation misses.
fn check_file(
    root: &Path,
    relative: &str,
    diagnostics: &mut Diagnostics,
    extract: impl Fn(&str) -> Vec<String>,
    docs: &str,
    kind: &str,
) -> Result<()> {
    let path = root.join(relative);
    let source = std::fs::read_to_string(&path)?;
    for name in extract(&source) {
        if !docs.contains(&name) {
            report(
                diagnostics,
                &label(root, &path),
                1,
                "doc-drift",
                format!("{kind} `{name}` is not mentioned in the documentation"),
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

fn cli_flags(source: &str) -> Vec<String> {
    let Some((_, remainder)) = source.split_once("struct Args {") else {
        return Vec::new();
    };
    let block = remainder
        .split_once("\n}")
        .map_or(remainder, |(block, _)| block);
    let mut flags = Vec::new();
    let mut attributes = String::new();
    for line in block.lines() {
        let line = line.trim();
        let field = line
            .strip_prefix("pub(super) ")
            .or_else(|| line.strip_prefix("pub "));
        if let Some(field) = field {
            let name = field.split(':').next().unwrap_or(field).trim();
            let flag = explicit_long(&attributes)
                .unwrap_or_else(|| format!("--{}", name.replace('_', "-")));
            flags.push(flag);
            attributes.clear();
        } else {
            attributes.push_str(line);
            attributes.push('\n');
        }
    }
    flags
}

fn explicit_long(attributes: &str) -> Option<String> {
    let rest = attributes.split_once("long = \"")?.1;
    let end = rest.find('"')?;
    Some(format!("--{}", &rest[..end]))
}

fn rpc_names(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("rpc ")?;
            let name = rest.split_once('(')?.0.trim();
            Some(name.to_owned())
        })
        .collect()
}

fn toml_keys(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            let line = line.trim().strip_prefix('#')?.trim();
            if !line.contains('=') {
                return None;
            }
            let key = line.split_once('=')?.0.trim();
            if key.is_empty()
                || !key
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '_')
            {
                return None;
            }
            Some(key.to_owned())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{cli_flags, db_options_fields, rpc_names, toml_keys, v1_routes};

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

    #[test]
    fn extracts_cli_flags() {
        let source = "struct Args {\n    #[arg(long)]\n    pub(super) data_dir: String,\n    #[arg(long = \"backup-pipe-arg\")]\n    pub(super) backup_pipe_args: Vec<String>,\n}\n";
        assert_eq!(cli_flags(source), ["--data-dir", "--backup-pipe-arg"]);
    }

    #[test]
    fn extracts_rpc_names() {
        let source = "service Storkv {\n  rpc Get(GetRequest) returns (GetReply);\n}\n";
        assert_eq!(rpc_names(source), ["Get"]);
    }

    #[test]
    fn extracts_toml_keys() {
        let source = "# data_dir = \"./data\"\n# [[scopes]]\n#   name = \"x\"\n";
        assert_eq!(toml_keys(source), ["data_dir", "name"]);
    }
}
