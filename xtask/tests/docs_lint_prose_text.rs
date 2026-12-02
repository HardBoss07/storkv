#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use xtask::docs_lint::prose::text::{is_procedural, without_inline_code};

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
