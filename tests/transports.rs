#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    clippy::redundant_pub_crate,
    unsafe_code,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

mod common;

#[path = "transports/support.rs"]
mod support;
#[path = "transports/uri.rs"]
mod uri;

#[path = "transports/adversarial.rs"]
mod adversarial;
#[path = "transports/grpc.rs"]
mod grpc;
#[path = "transports/http.rs"]
mod http;
#[path = "transports/http_metrics.rs"]
mod http_metrics;
#[path = "transports/native.rs"]
mod native;
#[path = "transports/tls_auth_matrix.rs"]
mod tls_auth_matrix;
#[path = "transports/watch.rs"]
mod watch;
#[path = "transports/ws.rs"]
mod ws;
