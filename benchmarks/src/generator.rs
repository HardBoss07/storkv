//! Key access distributions.

use crate::cli::Distribution;
use crate::rng::Rng;

/// Stateful key index generator.
#[derive(Debug, Clone)]
pub struct KeyGenerator {
    distribution: Distribution,
    keys: u64,
    rng: Rng,
}

impl KeyGenerator {
    /// Create a generator for a keyspace and a distribution.
    pub const fn new(distribution: Distribution, keys: u64, seed: u64) -> Self {
        Self {
            distribution,
            keys,
            rng: Rng::new(seed),
        }
    }

    /// Return the next key index.
    pub fn next_index(&mut self, operation: u64) -> u64 {
        if self.keys == 0 {
            return 0;
        }
        match self.distribution {
            Distribution::Sequential => operation % self.keys,
            Distribution::Uniform => self.rng.below(self.keys),
            Distribution::Zipf => {
                let hot = (self.keys / 10).max(1);
                if self.rng.below(100) < 90 {
                    self.rng.below(hot)
                } else {
                    self.rng.below(self.keys)
                }
            }
            Distribution::Range => (operation.saturating_mul(100)) % self.keys,
        }
    }
}
