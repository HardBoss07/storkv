//! Line-level checks for the prose rules.

use crate::docs_lint::{Diagnostics, report};

/// Past participles that are accepted as technical state adjectives.
const PASSIVE_ALLOW: &[&str] = &[
    "pinned",
    "configured",
    "encrypted",
    "expired",
    "retained",
    "bounded",
    "signed",
    "unsigned",
    "pronounced",
    "licensed",
    "required",
    "included",
    "disabled",
    "stopped",
    "fixed",
    "trusted",
    "installed",
    "locked",
    "dropped",
    "closed",
    "unbounded",
    "applied",
];

const COPULA: &[&str] = &["is", "are", "was", "were", "be", "been", "being"];

pub(super) fn check_dashes(text: &str, line: usize, file: &str, diagnostics: &mut Diagnostics) {
    if text.contains('\u{2014}') {
        report(diagnostics, file, line, "em-dash", "replace the em dash");
    }
    if text.contains('\u{2013}') {
        report(diagnostics, file, line, "en-dash", "replace the en dash");
    }
}

pub(super) fn check_passive(text: &str, line: usize, file: &str, diagnostics: &mut Diagnostics) {
    let words: Vec<&str> = text
        .split(|character: char| !character.is_ascii_alphabetic())
        .filter(|word| !word.is_empty())
        .collect();
    for pair in words.windows(2) {
        if COPULA.contains(&pair[0]) && pair[1].ends_with("ed") && !PASSIVE_ALLOW.contains(&pair[1])
        {
            report(
                diagnostics,
                file,
                line,
                "passive-voice",
                format!("rewrite `{} {}` in the active voice", pair[0], pair[1]),
            );
        }
    }
}

pub(super) fn check_sentences(text: &str, line: usize, file: &str, diagnostics: &mut Diagnostics) {
    let limit = if is_procedural(text) { 20 } else { 25 };
    for sentence in text.split(['.', '!', '?']) {
        let words = sentence
            .split_whitespace()
            .filter(|word| word.chars().any(char::is_alphanumeric))
            .count();
        if words > limit {
            report(
                diagnostics,
                file,
                line,
                "sentence-length",
                format!("sentence has {words} words; the limit is {limit}"),
            );
            return;
        }
    }
}

pub(super) fn check_terminology(
    text: &str,
    line: usize,
    file: &str,
    diagnostics: &mut Diagnostics,
) {
    let mut rest = 0;
    while let Some(position) = text[rest..].find("put-if") {
        let start = rest + position;
        let previous = text[..start].chars().next_back();
        if previous != Some('/') {
            report(
                diagnostics,
                file,
                line,
                "terminology",
                "write `put_if` for the operation; use `put-if` only in REST paths",
            );
            return;
        }
        rest = start + "put-if".len();
    }
}

fn is_procedural(text: &str) -> bool {
    let trimmed = text.trim_start();
    if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with('|') {
        return true;
    }
    let mut characters = trimmed.chars();
    let mut digits = 0;
    while characters
        .next()
        .is_some_and(|character| character.is_ascii_digit())
    {
        digits += 1;
    }
    digits > 0
}

pub(super) fn without_inline_code(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut in_code = false;
    for character in text.chars() {
        if character == '`' {
            in_code = !in_code;
            output.push(' ');
        } else if in_code {
            output.push(' ');
        } else {
            output.push(character);
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{is_procedural, without_inline_code};

    #[test]
    fn inline_code_is_removed() {
        let stripped = without_inline_code("use `storkvctl` now");
        assert!(!stripped.contains("storkvctl"));
        assert!(stripped.starts_with("use "));
    }

    #[test]
    fn list_items_are_procedural() {
        assert!(is_procedural("- Run the command."));
        assert!(!is_procedural("The command runs."));
    }
}
