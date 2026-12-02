#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use xtask::docs_lint::rustdoc::{doc_text, is_section_header};

#[test]
fn strips_doc_prefixes() {
    assert_eq!(doc_text("    /// text"), Some("text"));
    assert_eq!(doc_text("//! inner"), Some("inner"));
    assert_eq!(doc_text("//// plain comment"), None);
    assert_eq!(doc_text("let x = 1;"), None);
}

#[test]
fn detects_section_headers() {
    assert!(is_section_header("# Errors"));
    assert!(!is_section_header("# Example"));
}
