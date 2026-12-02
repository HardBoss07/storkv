//! Heading anchor collection for the link checker.

use std::collections::{BTreeMap, BTreeSet};

/// Collect heading anchors and keep GitHub-style suffixes for duplicates.
pub(super) fn collect_headings(text: &str) -> BTreeSet<String> {
    let mut headings = BTreeSet::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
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
            let base = slug(rest.trim_start_matches('#'));
            let count = counts.entry(base.clone()).or_insert(0);
            let anchor = if *count == 0 {
                base
            } else {
                format!("{base}-{count}")
            };
            *count += 1;
            headings.insert(anchor);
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
    use super::{collect_headings, slug};

    #[test]
    fn slug_matches_github() {
        assert_eq!(slug("Conditional write"), "conditional-write");
        assert_eq!(slug("`put_if` versus `put-if`"), "put_if-versus-put-if");
    }

    #[test]
    fn duplicate_headings_get_suffixes() {
        let headings = collect_headings("# Same\n# Same\n");
        assert!(headings.contains("same"));
        assert!(headings.contains("same-1"));
    }
}
