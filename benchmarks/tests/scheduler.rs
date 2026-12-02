#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use std::time::Duration;

use storkv_benchmarks::runner::scheduled_offset;

#[test]
fn open_loop_offsets_follow_the_arrival_rate() {
    assert_eq!(scheduled_offset(0, 100), Duration::ZERO);
    assert_eq!(scheduled_offset(1, 100), Duration::from_millis(10));
    assert_eq!(scheduled_offset(10, 100), Duration::from_millis(100));
    assert_eq!(scheduled_offset(100, 100), Duration::from_secs(1));
}

#[test]
fn open_loop_uses_sixty_four_bit_safe_math() {
    let offset = scheduled_offset(1_000_000, 1);
    assert_eq!(offset, Duration::from_secs(1_000_000));
    let saturated = scheduled_offset(u64::MAX, 1);
    assert!(saturated >= Duration::from_secs(1));
}
