#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use xtask::docs_lint::drift::http_json::{request_fields, response_keys};

#[test]
fn extracts_response_keys() {
    let source = "json!({\"found\": true, \"value_b64\": encode_base64(&bytes)})\n";
    assert_eq!(response_keys(source), ["found", "value_b64"]);
}

#[test]
fn ignores_string_values() {
    let source = "json!(\"kind\": \"put\")\n";
    assert_eq!(response_keys(source), ["kind"]);
}

#[test]
fn extracts_request_fields() {
    let source = "parsed.get(\"dest_dir\").and_then(Value::as_str);\nquery.get(name);\n";
    assert_eq!(request_fields(source), ["dest_dir"]);
}
