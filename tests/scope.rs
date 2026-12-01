#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

mod common;

#[path = "scope/concurrency.rs"]
mod concurrency;
#[path = "scope/isolation.rs"]
mod isolation;
#[path = "scope/lifecycle.rs"]
mod lifecycle;
#[path = "scope/persistence.rs"]
mod persistence;
#[path = "scope/storage_mode.rs"]
mod storage_mode;
#[path = "scope/ttl_guardrails.rs"]
mod ttl_guardrails;
#[path = "scope/wal_pinning.rs"]
mod wal_pinning;
