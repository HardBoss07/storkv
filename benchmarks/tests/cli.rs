#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use clap::Parser;

use storkv_benchmarks::Args;
use storkv_benchmarks::cli::{Distribution, Mode, Profile, Tier, Transport, WorkloadKind};

fn parse(values: &[&str]) -> Args {
    let arguments = std::iter::once("storkv-benchmarks".to_owned())
        .chain(values.iter().map(|value| (*value).to_owned()));
    Args::try_parse_from(arguments).expect("parse arguments")
}

#[test]
fn parses_server_etcd_run() {
    let args = parse(&[
        "--mode",
        "server",
        "--transport",
        "etcd",
        "--target",
        "127.0.0.1:8080",
        "--workload",
        "w-e",
        "--distribution",
        "zipf",
        "--rate",
        "1000",
    ]);
    assert_eq!(args.mode, Mode::Server);
    assert_eq!(args.transport, Transport::Etcd);
    assert_eq!(args.workload, WorkloadKind::WE);
    assert_eq!(args.distribution, Distribution::Zipf);
    assert_eq!(args.rate, Some(1000));
    assert!(args.validate().is_ok());
}

#[test]
fn rejects_missing_server_target() {
    let args = parse(&["--mode", "server"]);
    assert!(args.validate().is_err());
}

#[test]
fn rejects_zero_values() {
    assert!(parse(&["--threads", "0"]).validate().is_err());
    assert!(parse(&["--operations", "0"]).validate().is_err());
    assert!(parse(&["--rate", "0"]).validate().is_err());
}

#[test]
fn profile_durations_and_overrides() {
    let quick = parse(&["--profile", "quick"]);
    assert_eq!(quick.warmup_secs(), 1);
    assert_eq!(quick.measure_secs(), 3);
    let full = parse(&["--profile", "full"]);
    assert_eq!(full.warmup_secs(), 300);
    assert_eq!(full.measure_secs(), 1500);
    let override_args = parse(&[
        "--profile",
        "full",
        "--warmup-secs",
        "2",
        "--measure-secs",
        "4",
    ]);
    assert_eq!(override_args.warmup_secs(), 2);
    assert_eq!(override_args.measure_secs(), 4);
    assert_eq!(override_args.profile, Profile::Full);
}

#[test]
fn tier_presets_match_the_plan() {
    assert_eq!(Tier::T1.cpuset(), "0,2");
    assert_eq!(Tier::T1.memory(), "4g");
    assert_eq!(Tier::T2.cpuset(), "0,2,4,6");
    assert_eq!(Tier::T2.memory(), "8g");
    assert_eq!(Tier::T3.memory(), "8g");
    assert_eq!(Tier::T4.memory(), "16g");
    assert_eq!(Tier::T5.cpuset(), "0,2");
}
