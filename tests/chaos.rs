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

#[path = "chaos/compaction.rs"]
mod compaction;
#[path = "chaos/faults.rs"]
mod faults;
#[path = "chaos/flush.rs"]
mod flush;
#[path = "chaos/lock.rs"]
mod lock;
#[path = "chaos/manifest.rs"]
mod manifest;
#[path = "chaos/support.rs"]
mod support;
#[path = "chaos/wal.rs"]
mod wal;
