#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

pub mod common;

#[path = "tui/args.rs"]
mod args;
#[path = "tui/backup_panel.rs"]
mod backup_panel;
#[path = "tui/input.rs"]
mod input;
#[path = "tui/live.rs"]
mod live;
#[path = "tui/metrics.rs"]
mod metrics;
#[path = "tui/render.rs"]
mod render;
#[path = "tui/support.rs"]
pub mod support;
