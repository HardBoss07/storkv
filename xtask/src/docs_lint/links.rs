//! Markdown link integrity and reachability checks.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use super::{Diagnostics, label, report};
use crate::error::Result;

/// Check every relative link and anchor, then look for orphan pages.
///
/// # Errors
///
/// Returns an error when a file cannot be read or canonicalized.
pub(super) fn check(root: &Path, files: &[PathBuf], diagnostics: &mut Diagnostics) -> Result<()> {
    let mut headings: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();
    let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
    for path in files {
        let text = std::fs::read_to_string(path)?;
        let key = std::fs::canonicalize(path)?;
        headings.insert(key.clone(), collect_headings(&text));
        texts.insert(key, text);
    }

    let mut edges: BTreeMap<PathBuf, BTreeSet<PathBuf>> = BTreeMap::new();
    for (source, text) in &texts {
        let base = source.parent().unwrap_or(source);
        for (line, target) in extract_links(text) {
            check_link(
                root,
                source,
                base,
                line,
                &target,
                &headings,
                &mut edges,
                diagnostics,
            )?;
        }
    }

    check_reachability(root, files, &texts, &edges, diagnostics)?;
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "the link checker passes each piece of scan context"
)]
fn check_link(
    root: &Path,
    source: &Path,
    base: &Path,
    line: usize,
    target: &str,
    headings: &BTreeMap<PathBuf, BTreeSet<String>>,
    edges: &mut BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    diagnostics: &mut Diagnostics,
) -> Result<()> {
    if target.is_empty()
        || target.starts_with("http://")
        || target.starts_with("https://")
        || target.starts_with("mailto:")
        || target.starts_with("//")
    {
        return Ok(());
    }
    let (path_part, anchor) = target
        .split_once('#')
        .map_or((target, None), |(path, anchor)| (path, Some(anchor)));
    let destination = if path_part.is_empty() {
        source.to_path_buf()
    } else {
        base.join(path_part)
    };
    if !destination.exists() {
        report(
            diagnostics,
            &label(root, source),
            line,
            "link-integrity",
            format!("relative link does not resolve: {target}"),
        );
        return Ok(());
    }
    let destination = std::fs::canonicalize(&destination)?;
    edges
        .entry(source.to_path_buf())
        .or_default()
        .insert(destination.clone());
    if let Some(anchor) = anchor
        && !anchor.is_empty()
        && destination
            .extension()
            .is_some_and(|extension| extension == "md")
        && !headings
            .get(&destination)
            .is_some_and(|set| set.contains(anchor))
    {
        report(
            diagnostics,
            &label(root, source),
            line,
            "link-integrity",
            format!("link anchor does not exist: #{anchor}"),
        );
    }
    Ok(())
}

fn check_reachability(
    root: &Path,
    files: &[PathBuf],
    texts: &BTreeMap<PathBuf, String>,
    edges: &BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    diagnostics: &mut Diagnostics,
) -> Result<()> {
    let mut start: BTreeSet<PathBuf> = BTreeSet::new();
    for path in files {
        if path.file_name().is_some_and(|name| name == "README.md")
            || path.file_name().is_some_and(|name| name == "index.md")
        {
            start.insert(std::fs::canonicalize(path)?);
        }
    }
    let mut seen = start.clone();
    let mut queue: VecDeque<PathBuf> = start.into_iter().collect();
    while let Some(current) = queue.pop_front() {
        if let Some(next) = edges.get(&current) {
            for destination in next {
                if seen.insert(destination.clone()) {
                    queue.push_back(destination.clone());
                }
            }
        }
    }
    for path in files {
        let key = std::fs::canonicalize(path)?;
        if !seen.contains(&key) && texts.contains_key(&key) {
            report(
                diagnostics,
                &label(root, path),
                1,
                "orphan-page",
                "no index page or README links to this file",
            );
        }
    }
    Ok(())
}

fn collect_headings(text: &str) -> BTreeSet<String> {
    let mut headings = BTreeSet::new();
    let mut in_fence = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('#') {
            headings.insert(slug(rest.trim_start_matches('#')));
        }
        for attribute in ["name=\"", "id=\""] {
            if let Some(position) = line.find(&format!("<a {attribute}"))
                && let Some(start) = line[position..].find(attribute)
            {
                let rest = &line[position + start + attribute.len()..];
                if let Some(end) = rest.find('"') {
                    headings.insert(rest[..end].to_owned());
                }
            }
        }
    }
    headings
}

fn extract_links(text: &str) -> Vec<(usize, String)> {
    let mut links = Vec::new();
    let mut in_fence = false;
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let mut rest = line;
        while let Some(position) = rest.find("](") {
            let after = &rest[position + 2..];
            let Some(end) = after.find(')') else {
                break;
            };
            let target = clean_target(&after[..end]);
            if !target.is_empty() {
                links.push((index + 1, target));
            }
            rest = &after[end + 1..];
        }
    }
    links
}

fn clean_target(target: &str) -> String {
    let target = target.trim();
    let target = target.strip_prefix('<').map_or(target, |inner| {
        inner.split_once('>').map_or(inner, |(path, _)| path)
    });
    target
        .split_whitespace()
        .next()
        .map_or(target, |path| path)
        .to_owned()
}

fn slug(heading: &str) -> String {
    let mut slug = String::new();
    for character in heading.trim().chars() {
        if character.is_alphanumeric() {
            slug.extend(character.to_lowercase());
        } else if character == ' ' {
            slug.push('-');
        } else if character == '-' || character == '_' {
            slug.push(character);
        }
    }
    slug
}

#[cfg(test)]
mod tests {
    use super::{clean_target, slug};

    #[test]
    fn slug_matches_github() {
        assert_eq!(slug("Conditional write"), "conditional-write");
        assert_eq!(slug("`put_if` versus `put-if`"), "put_if-versus-put-if");
    }

    #[test]
    fn targets_drop_titles() {
        assert_eq!(clean_target("page.md \"title\""), "page.md");
        assert_eq!(clean_target("<page.md>"), "page.md");
    }
}
