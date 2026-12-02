#![allow(
    missing_docs,
    unreachable_pub,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic_in_result_fn,
    clippy::tests_outside_test_module,
    reason = "integration test binaries assert via panics and define top-level #[test] functions"
)]

use storkv_benchmarks::cli::{Distribution, Entropy};
use storkv_benchmarks::generator::KeyGenerator;
use storkv_benchmarks::payload::PayloadProfile;
use storkv_benchmarks::rng::Rng;

#[test]
fn payload_sizes_are_exact() {
    for (key_size, value_size) in [(16, 128), (32, 1024), (32, 32 * 1024)] {
        let profile = PayloadProfile {
            key_size,
            value_size,
            entropy: Entropy::Random,
        };
        let mut rng = Rng::new(7);
        assert_eq!(profile.key(42).len(), key_size);
        assert_eq!(profile.value(&mut rng).len(), value_size);
    }
}

#[test]
fn json_payload_is_compressible_text() {
    let profile = PayloadProfile {
        key_size: 16,
        value_size: 256,
        entropy: Entropy::Json,
    };
    let mut rng = Rng::new(1);
    let value = profile.value(&mut rng);
    assert_eq!(value[0], b'{');
    assert_eq!(value[value.len() - 1], b'}');
    assert!(value.windows(8).any(|window| window == b"aaaaaaaa"));
}

#[test]
fn keys_are_deterministic() {
    let profile = PayloadProfile {
        key_size: 16,
        value_size: 8,
        entropy: Entropy::Random,
    };
    assert_eq!(profile.key(123), profile.key(123));
    assert_ne!(profile.key(123), profile.key(124));
}

#[test]
fn zipf_targets_the_hot_ten_percent() {
    let keys = 1000;
    let mut generator = KeyGenerator::new(Distribution::Zipf, keys, 99);
    let mut hot = 0;
    for operation in 0..10_000 {
        if generator.next_index(operation) < keys / 10 {
            hot += 1;
        }
    }
    assert!(hot > 8_000, "hot key share was {hot}");
}

#[test]
fn sequential_keys_cycle_through_the_keyspace() {
    let mut generator = KeyGenerator::new(Distribution::Sequential, 10, 1);
    let indices: Vec<u64> = (0..12).map(|op| generator.next_index(op)).collect();
    assert_eq!(indices, vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 1]);
}
