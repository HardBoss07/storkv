#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use xtask::docs_lint::links::headings::{collect_headings, slug};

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
