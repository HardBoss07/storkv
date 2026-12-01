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

#[path = "wal/concurrency.rs"]
mod concurrency;
#[path = "wal/durability.rs"]
mod durability;
#[path = "wal/frames.rs"]
mod frames;
#[path = "wal/rotation.rs"]
mod rotation;
