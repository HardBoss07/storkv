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

#[path = "mvcc/concurrency.rs"]
mod concurrency;
#[path = "mvcc/isolation.rs"]
mod isolation;
#[path = "mvcc/merge_partial.rs"]
mod merge_partial;
#[path = "mvcc/merge_ttl.rs"]
mod merge_ttl;
#[path = "mvcc/occ.rs"]
mod occ;
#[path = "mvcc/proptest_oracle.rs"]
mod proptest_oracle;
#[path = "mvcc/put_if.rs"]
mod put_if;
#[path = "mvcc/range_tombstone.rs"]
mod range_tombstone;
#[path = "mvcc/scan_limits.rs"]
mod scan_limits;
#[path = "mvcc/scans.rs"]
mod scans;
#[path = "mvcc/sequencing.rs"]
mod sequencing;
#[path = "mvcc/ttl.rs"]
mod ttl;
