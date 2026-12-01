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

#[path = "compaction/background.rs"]
mod background;
#[path = "compaction/backpressure.rs"]
mod backpressure;
#[path = "compaction/fifo.rs"]
mod fifo;
#[path = "compaction/folding.rs"]
mod folding;
#[path = "compaction/leveled.rs"]
mod leveled;
#[path = "compaction/range.rs"]
mod range;
#[path = "compaction/retention.rs"]
mod retention;
#[path = "compaction/snapshots.rs"]
mod snapshots;
