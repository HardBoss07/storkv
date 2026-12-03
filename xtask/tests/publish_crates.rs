//! Publish order and sparse-index mapping tests.

#![allow(
    clippy::tests_outside_test_module,
    reason = "integration test binaries define top-level #[test] functions"
)]

use xtask::publish_crates::{CRATES, index_url};

#[test]
fn crates_follow_dependency_order() {
    let expected = [
        "storkv-proto",
        "storkv-core",
        "storkv-client",
        "storkv-server",
        "storkv-sdk",
        "storkv-cli",
        "storkv-tui",
        "storkv-ffi",
        "storkv",
    ];
    assert_eq!(CRATES, expected);
}

#[test]
fn sparse_index_paths_match_crates_io_rules() {
    assert_eq!(index_url("a"), "https://index.crates.io/1/a");
    assert_eq!(index_url("ab"), "https://index.crates.io/2/ab");
    assert_eq!(index_url("abc"), "https://index.crates.io/3/a/abc");
    assert_eq!(
        index_url("storkv-proto"),
        "https://index.crates.io/st/or/storkv-proto"
    );
    assert_eq!(index_url("storkv"), "https://index.crates.io/st/or/storkv");
}
