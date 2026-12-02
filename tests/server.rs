#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    clippy::redundant_pub_crate,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

mod common;

#[path = "server/admin.rs"]
mod admin;
#[path = "server/backup.rs"]
mod backup;
#[path = "server/concurrency.rs"]
mod concurrency;
#[path = "server/config.rs"]
mod config;
#[path = "server/lifecycle.rs"]
mod lifecycle;
#[path = "server/put_if.rs"]
mod put_if;
#[path = "server/replication.rs"]
mod replication;
#[path = "server/replication_snapshot.rs"]
mod replication_snapshot;
#[path = "server/support.rs"]
mod support;
#[path = "server/transactions.rs"]
mod transactions;
#[path = "server/transport.rs"]
mod transport;
#[path = "server/watch.rs"]
mod watch;
