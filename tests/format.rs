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

#[path = "format/block_cache.rs"]
mod block_cache;
#[path = "format/golden.rs"]
mod golden;
#[path = "format/hardening.rs"]
mod hardening;
#[path = "format/keys.rs"]
mod keys;
#[path = "format/layout.rs"]
mod layout;
#[path = "format/manifest.rs"]
mod manifest;
#[path = "format/sstable.rs"]
mod sstable;
#[path = "format/wal.rs"]
mod wal;
