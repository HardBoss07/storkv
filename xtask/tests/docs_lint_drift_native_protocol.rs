#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use xtask::docs_lint::drift::native_protocol::request_variants;

#[test]
fn extracts_request_variants() {
    let source = "pub enum Request {\n    /// docs\n    Ping,\n    Get {\n        scope_id: u32,\n    },\n    ConfigureConsistency {\n        consistency: u8,\n    },\n}\n";
    assert_eq!(
        request_variants(source),
        ["Ping", "Get", "ConfigureConsistency"]
    );
}

#[test]
fn missing_enum_returns_no_variants() {
    assert_eq!(
        request_variants("pub enum Other { Ping }"),
        Vec::<String>::new()
    );
}
