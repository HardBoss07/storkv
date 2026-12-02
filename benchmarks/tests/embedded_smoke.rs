#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn quick_embedded_run_completes() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let directory =
        std::env::temp_dir().join(format!("storkv-bench-smoke-{}-{stamp}", std::process::id()));
    let arguments = vec![
        "--mode".to_owned(),
        "embedded".to_owned(),
        "--profile".to_owned(),
        "quick".to_owned(),
        "--warmup-secs".to_owned(),
        "0".to_owned(),
        "--measure-secs".to_owned(),
        "1".to_owned(),
        "--operations".to_owned(),
        "200".to_owned(),
        "--keys".to_owned(),
        "100".to_owned(),
        "--workload".to_owned(),
        "w-a".to_owned(),
        "--data-dir".to_owned(),
        directory.display().to_string(),
    ];
    let result = storkv_benchmarks::run(arguments);
    let _ = std::fs::remove_dir_all(&directory);
    result.expect("quick embedded run");
}
