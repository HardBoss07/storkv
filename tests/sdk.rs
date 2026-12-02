#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    clippy::redundant_pub_crate,
    clippy::used_underscore_binding,
    clippy::significant_drop_tightening,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

mod common;

#[path = "sdk/backend.rs"]
mod backend;
#[path = "sdk/cache.rs"]
mod cache;
#[path = "sdk/cache_networked.rs"]
mod cache_networked;
#[path = "sdk/collection.rs"]
mod collection;
#[path = "sdk/pool.rs"]
mod pool;
#[path = "sdk/support.rs"]
mod support;
#[path = "sdk/transaction.rs"]
mod transaction;
#[path = "sdk/watch.rs"]
mod watch;
