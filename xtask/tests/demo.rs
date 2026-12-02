#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use std::net::TcpListener;
use std::process::Command;

use xtask::cli::{self, Action};

fn parse(arguments: &[&str]) -> xtask::error::Result<Action> {
    cli::parse(arguments.iter().map(|value| (*value).to_owned()))
}

#[test]
fn accepts_headless_duration_and_port() {
    let action = parse(&[
        "demo",
        "--headless",
        "--duration-secs",
        "3",
        "--port",
        "7990",
    ])
    .expect("parse demo");
    match action {
        Action::Demo(options) => {
            assert!(options.headless);
            assert_eq!(options.duration_secs, 3);
            assert_eq!(options.port, 7990);
        }
        _ => panic!("expected the demo action"),
    }
}

#[test]
fn rejects_bad_duration() {
    assert!(parse(&["demo", "--duration-secs", "soon"]).is_err());
    assert!(parse(&["demo", "--duration-secs", "0"]).is_err());
}

#[test]
fn rejects_bad_port() {
    assert!(parse(&["demo", "--port", "eighty"]).is_err());
    assert!(parse(&["demo", "--port", "65531"]).is_err());
}

#[test]
fn rejects_unknown_flag() {
    assert!(parse(&["demo", "--turbo"]).is_err());
}

#[test]
fn headless_smoke_runs_all_protocols() {
    let base = free_base_port();
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args([
            "demo",
            "--headless",
            "--duration-secs",
            "1",
            "--port",
            &base.to_string(),
        ])
        .output()
        .expect("run xtask demo");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "demo failed: {stderr}\n{stdout}");
    for line in [
        "native (ycsb): ok",
        "http (PUT, GET): ok",
        "etcd v3 (put, range): ok",
        "redis (SET, GET): ok",
        "memcached (set, get): ok",
    ] {
        assert!(stdout.contains(line), "missing `{line}` in:\n{stdout}");
    }
}

fn free_base_port() -> u16 {
    for _ in 0..100 {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind probe");
        let base = listener.local_addr().expect("probe address").port();
        drop(listener);
        if base > 65530 {
            continue;
        }
        let mut probes = Vec::new();
        let mut free = true;
        for offset in 0..=5 {
            let Ok(probe) = TcpListener::bind(("127.0.0.1", base + offset)) else {
                free = false;
                break;
            };
            probes.push(probe);
        }
        if free {
            drop(probes);
            return base;
        }
    }
    panic!("no free port range found");
}
