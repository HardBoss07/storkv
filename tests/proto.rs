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

#[path = "proto/framing.rs"]
mod framing;
#[path = "proto/fuzz.rs"]
mod fuzz;
#[path = "proto/helpers.rs"]
mod helpers;
#[path = "proto/put_if.rs"]
mod put_if;
#[path = "proto/rejection.rs"]
mod rejection;
#[path = "proto/roundtrip.rs"]
mod roundtrip;
#[path = "proto/support.rs"]
mod support;
