//! Reverse CLI flag guard for `storkvd` and `storkvctl`.

use std::path::{Path, PathBuf};

use super::super::{Diagnostics, label, report};
use super::read_file;
use crate::error::Result;

/// Reject a documented `storkvd` or `storkvctl` flag that the binary omits.
///
/// # Errors
///
/// Returns an error when a source or documentation file cannot be read.
pub(super) fn check(root: &Path, files: &[PathBuf], diagnostics: &mut Diagnostics) -> Result<()> {
    let server = read_file(root, "crates/storkv-server/src/bin/storkvd/args.rs")?;
    let ctl = read_file(root, "crates/storkv-cli/src/bin/storkvctl/cli.rs")?;
    let mut server_flags = long_flags(&server);
    server_flags.extend(["--help".to_owned(), "--version".to_owned()]);
    let server_values = value_flags(&server);
    let mut ctl_flags = long_flags(&ctl);
    ctl_flags.extend(["--help".to_owned(), "--version".to_owned()]);
    let ctl_values = value_flags(&ctl);

    for path in files {
        let text = std::fs::read_to_string(path)?;
        let file = label(root, path);
        for (line, command) in invocations(&text) {
            let (binary, valid, values) = if command.contains("storkvctl") {
                ("storkvctl", &ctl_flags, &ctl_values)
            } else if command.contains("storkvd") {
                ("storkvd", &server_flags, &server_values)
            } else {
                continue;
            };
            for flag in unknown_flags(&command, valid, values) {
                report(
                    diagnostics,
                    &file,
                    line,
                    "cli-flag",
                    format!("`{binary}` does not accept `{flag}`"),
                );
            }
        }
    }
    Ok(())
}

/// Extract every `#[arg(long)]` flag name from a Clap source file.
fn long_flags(source: &str) -> Vec<String> {
    flag_specs(source)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

/// Return the flags whose field receives a value, not a boolean switch.
fn value_flags(source: &str) -> Vec<String> {
    flag_specs(source)
        .into_iter()
        .filter_map(|(name, takes_value)| takes_value.then_some(name))
        .collect()
}

/// Extract each long flag and whether its field type is not `bool`.
fn flag_specs(source: &str) -> Vec<(String, bool)> {
    let mut flags = Vec::new();
    let mut attribute = String::new();
    let mut in_attribute = false;
    let mut pending = false;
    let mut explicit = None;
    for line in source.lines() {
        let trimmed = line.trim();
        if in_attribute {
            attribute.push(' ');
            attribute.push_str(trimmed);
            if trimmed.contains(")]") {
                in_attribute = false;
                if attribute.contains("long") {
                    pending = true;
                    explicit = explicit_long(&attribute);
                }
            }
            continue;
        }
        if trimmed.starts_with("#[arg(") {
            attribute.clear();
            attribute.push_str(trimmed);
            if trimmed.contains(")]") {
                if attribute.contains("long") {
                    pending = true;
                    explicit = explicit_long(&attribute);
                }
            } else {
                in_attribute = true;
            }
            continue;
        }
        if !pending {
            continue;
        }
        let Some((name, field_type)) = field_parts(trimmed) else {
            continue;
        };
        let flag = explicit
            .take()
            .unwrap_or_else(|| format!("--{}", name.replace('_', "-")));
        let takes_value = !field_type.trim_start().starts_with("bool");
        flags.push((flag, takes_value));
        pending = false;
    }
    flags.sort();
    flags.dedup();
    flags
}

fn explicit_long(attributes: &str) -> Option<String> {
    let rest = attributes.split_once("long = \"")?.1;
    let end = rest.find('"')?;
    Some(format!("--{}", &rest[..end]))
}

fn field_parts(line: &str) -> Option<(&str, &str)> {
    let line = line
        .strip_prefix("pub(super) ")
        .or_else(|| line.strip_prefix("pub(crate) "))
        .or_else(|| line.strip_prefix("pub "))
        .unwrap_or(line);
    let (name, field_type) = line.split_once(':')?;
    let name = name.trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
    {
        return None;
    }
    Some((name, field_type))
}

/// Join backslash continuations and keep the lines that invoke a binary.
fn invocations(text: &str) -> Vec<(usize, String)> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut start = 1;
    for (index, line) in text.lines().enumerate() {
        if current.is_empty() {
            start = index + 1;
        }
        let continuation = line.trim_end().ends_with('\\');
        current.push_str(line.trim_end().trim_end_matches('\\'));
        current.push(' ');
        if continuation {
            continue;
        }
        result.push((start, std::mem::take(&mut current)));
    }
    if !current.is_empty() {
        result.push((start, current));
    }
    result.retain(|(_, command)| command.contains("storkvd") || command.contains("storkvctl"));
    result
}

/// Return every documented flag that the valid set does not contain.
///
/// A token that directly follows a value flag is its value. The scan skips it,
/// so a value such as `--bucket` is not reported as a flag.
fn unknown_flags(command: &str, valid: &[String], values: &[String]) -> Vec<String> {
    let tokens: Vec<&str> = command.split_whitespace().collect();
    let mut flags = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let Some(after) = tokens[index].strip_prefix("--") else {
            index += 1;
            continue;
        };
        let count = after
            .chars()
            .take_while(|character| character.is_ascii_alphanumeric() || *character == '-')
            .count();
        if count == 0 {
            index += 1;
            continue;
        }
        let flag = format!("--{}", &after[..count]);
        if valid.contains(&flag) {
            let next_is_flag = tokens
                .get(index + 1)
                .is_some_and(|next| next.starts_with("--"));
            index += if values.contains(&flag) && next_is_flag {
                2
            } else {
                1
            };
            continue;
        }
        flags.push(flag);
        index += 1;
    }
    flags.sort();
    flags.dedup();
    flags
}

#[cfg(test)]
mod tests {
    use super::{invocations, long_flags, unknown_flags};

    #[test]
    fn extracts_multiline_flags() {
        let source = "struct Args {\n    #[arg(\n        long,\n        env = \"STORKV_DATA_DIR\"\n    )]\n    pub(super) data_dir: String,\n    #[arg(long = \"backup-pipe-arg\")]\n    pub(super) backup_pipe_args: Vec<String>,\n}\n";
        assert_eq!(long_flags(source), ["--backup-pipe-arg", "--data-dir"]);
    }

    #[test]
    fn joins_continuation_lines() {
        let text = "# title\nstorkvd \\\n  --data-dir ./data \\\n  --listen 127.0.0.1:7878\n";
        let commands = invocations(text);
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].0, 2);
        assert!(commands[0].1.contains("--listen"));
    }

    #[test]
    fn reports_unknown_flags_only() {
        let valid = ["--data-dir".to_owned(), "--listen".to_owned()];
        let command = "storkvd --data-dir x --typo y --<flag>";
        assert_eq!(unknown_flags(command, &valid, &[]), ["--typo"]);
    }

    #[test]
    fn skips_a_value_that_starts_with_dashes() {
        let valid = ["--backup-pipe-arg".to_owned()];
        let values = ["--backup-pipe-arg".to_owned()];
        let command = "storkvd --backup-pipe-arg --bucket --backup-pipe-arg prod";
        assert_eq!(
            unknown_flags(command, &valid, &values),
            Vec::<String>::new()
        );
    }
}
