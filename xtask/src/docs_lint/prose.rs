//! Prose rules for the documentation lint.

use std::path::Path;

use grep_matcher::Matcher;
use grep_regex::RegexMatcher;
use grep_searcher::{Searcher, sinks::UTF8};

mod text;

use super::{Diagnostics, report};
use crate::error::{Result, XtaskError};

/// Matchers that the prose rules apply to each line.
struct Rules {
    contraction: RegexMatcher,
    vague: RegexMatcher,
    wrong_term: RegexMatcher,
}

impl Rules {
    fn new() -> Result<Self> {
        Ok(Self {
            contraction: build(r"(?i)\b(don't|can't|isn't|won't|it's|you're|we're|doesn't)\b")?,
            vague: build(r"(?i)\b(etc\.|e\.g\.|i\.e\.|simply|just|easily|please|note that)\b")?,
            wrong_term: build(r"\b(Storkvd|Storkvctl|Storkv-Top|Storkv-top|storkv_top)\b")?,
        })
    }
}

/// Check one Markdown file for prose violations.
///
/// # Errors
///
/// Returns an error when the file cannot be scanned.
pub(super) fn check(path: &Path, file: &str, diagnostics: &mut Diagnostics) -> Result<()> {
    let rules = Rules::new()?;
    let all = build(r"^")?;
    let mut searcher = Searcher::new();
    let mut in_fence = false;
    searcher
        .search_path(
            &all,
            path,
            UTF8(|line_number, line| {
                let text = line.trim_end_matches(['\n', '\r']);
                check_line(
                    text,
                    line_number as usize,
                    file,
                    &rules,
                    &mut in_fence,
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

fn check_line(
    text: &str,
    line: usize,
    file: &str,
    rules: &Rules,
    in_fence: &mut bool,
    diagnostics: &mut Diagnostics,
) {
    text::check_dashes(text, line, file, diagnostics);
    let trimmed = text.trim_start();
    if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
        *in_fence = !*in_fence;
        return;
    }
    if *in_fence {
        return;
    }
    let visible = text::without_inline_code(text);
    if rules
        .contraction
        .is_match(visible.as_bytes())
        .is_ok_and(|found| found)
    {
        report(
            diagnostics,
            file,
            line,
            "contraction",
            "use the expanded form",
        );
    }
    if rules
        .vague
        .is_match(visible.as_bytes())
        .is_ok_and(|found| found)
    {
        report(
            diagnostics,
            file,
            line,
            "vague-phrasing",
            "use a precise term and remove filler",
        );
    }
    if rules
        .wrong_term
        .is_match(visible.as_bytes())
        .is_ok_and(|found| found)
    {
        report(
            diagnostics,
            file,
            line,
            "terminology",
            "use `storkvd`, `storkvctl`, or `storkv-top`",
        );
    }
    text::check_passive(&visible, line, file, diagnostics);
    text::check_sentences(&visible, line, file, diagnostics);
    text::check_terminology(&visible, line, file, diagnostics);
}

fn build(pattern: &str) -> Result<RegexMatcher> {
    RegexMatcher::new(pattern).map_err(|error| {
        XtaskError::Layout(format!("invalid docs-lint pattern `{pattern}`: {error}"))
    })
}
