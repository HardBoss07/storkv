#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use std::path::Path;

use xtask::docs_lint::label;

#[test]
fn label_uses_forward_slashes() {
    let root = Path::new("root");
    let path = root.join("docs").join("guide.md");
    assert_eq!(label(root, &path), "docs/guide.md");
}
