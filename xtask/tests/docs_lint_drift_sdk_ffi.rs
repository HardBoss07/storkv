#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use xtask::docs_lint::drift::sdk_ffi::{ffi_symbols, rust_sdk_methods};

#[test]
fn extracts_c_symbols() {
    let source = "pub unsafe extern \"C\" fn storkv_put(\n    scope: *mut Handle,\n) {\n}\n";
    assert_eq!(ffi_symbols(source), ["storkv_put"]);
}

#[test]
fn ignores_non_storkv_externs() {
    let source = "pub extern \"C\" fn other() {}\n";
    assert_eq!(ffi_symbols(source), Vec::<String>::new());
}

#[test]
fn extracts_rust_async_methods() {
    let source = "impl Scope {\n    pub async fn put(&self) {}\n    pub async fn new() {}\n}\n";
    assert_eq!(rust_sdk_methods(source), ["put"]);
}
