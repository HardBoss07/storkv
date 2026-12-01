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

#[path = "client/admin.rs"]
mod admin;
#[path = "client/async_crud.rs"]
mod async_crud;
#[path = "client/async_tx.rs"]
mod async_tx;
#[path = "client/concurrency.rs"]
mod concurrency;
#[path = "client/support.rs"]
mod support;
#[path = "client/sync.rs"]
mod sync;
#[path = "client/transport.rs"]
mod transport;
#[path = "client/unix.rs"]
mod unix;
