#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use xtask::bench::BenchMode;
use xtask::cli::{self, Action};

fn parse(arguments: &[&str]) -> xtask::error::Result<Action> {
    cli::parse(arguments.iter().map(|value| (*value).to_owned()))
}

fn options(arguments: &[&str]) -> xtask::bench::BenchOptions {
    match parse(arguments).expect("parse bench") {
        Action::Bench(options) => options,
        _ => panic!("expected the bench action"),
    }
}

#[test]
fn uses_defaults() {
    let options = options(&["bench"]);
    assert_eq!(options.duration_secs, 5);
    assert_eq!(options.workload, "w-a");
    assert_eq!(options.distribution, "zipf");
    assert!(options.threads >= 1);
    assert_eq!(options.mode, BenchMode::Embedded);
    assert!(options.target.is_none());
    assert!(options.output.is_none());
}

#[test]
fn accepts_positional_seconds() {
    assert_eq!(options(&["bench", "10"]).duration_secs, 10);
}

#[test]
fn accepts_duration_flag() {
    assert_eq!(
        options(&["bench", "--duration-secs", "300"]).duration_secs,
        300
    );
}

#[test]
fn rejects_bad_seconds() {
    assert!(parse(&["bench", "0"]).is_err());
    assert!(parse(&["bench", "soon"]).is_err());
    assert!(parse(&["bench", "--duration-secs", "0"]).is_err());
    assert!(parse(&["bench", "--duration-secs", "soon"]).is_err());
}

#[test]
fn rejects_bad_threads() {
    assert!(parse(&["bench", "--threads", "0"]).is_err());
    assert!(parse(&["bench", "--threads", "many"]).is_err());
}

#[test]
fn requires_target_for_server_mode() {
    assert!(parse(&["bench", "--mode", "server"]).is_err());
    let options = options(&["bench", "--mode", "server", "--target", "127.0.0.1:7878"]);
    assert_eq!(options.mode, BenchMode::Server);
    assert_eq!(options.target.as_deref(), Some("127.0.0.1:7878"));
}

#[test]
fn rejects_unknown_mode_and_option() {
    assert!(parse(&["bench", "--mode", "cloud"]).is_err());
    assert!(parse(&["bench", "--turbo"]).is_err());
}

#[test]
fn system_summary_reports_the_specs_block() {
    let summary = xtask::bench::sysinfo::summary();
    for line in [
        "System Specs",
        "OS / Arch:",
        "Logical Cores:",
        "Profile: release",
    ] {
        assert!(summary.contains(line), "missing `{line}` in:\n{summary}");
    }
}
