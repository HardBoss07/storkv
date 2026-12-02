#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use storkv_benchmarks::histogram::Histogram;

fn thousand_samples() -> Histogram {
    Histogram::from_samples((1..=1000).collect())
}

#[test]
fn per_mille_maps_to_the_expected_sample() {
    let histogram = thousand_samples();
    assert_eq!(histogram.per_mille(0), 1);
    assert_eq!(histogram.per_mille(500), 500);
    assert_eq!(histogram.per_mille(999), 999);
    assert_eq!(histogram.per_mille(1000), 1000);
}

#[test]
fn per_mille_clamps_above_one_thousand() {
    let histogram = thousand_samples();
    assert_eq!(histogram.per_mille(2000), 1000);
}

#[test]
fn per_mille_of_an_empty_histogram_is_zero() {
    let histogram = Histogram::from_samples(Vec::new());
    assert_eq!(histogram.per_mille(999), 0);
}
