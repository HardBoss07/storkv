#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use xtask::docs_lint::links::clean_target;

#[test]
fn targets_drop_titles() {
    assert_eq!(clean_target("page.md \"title\""), "page.md");
    assert_eq!(clean_target("<page.md>"), "page.md");
}
