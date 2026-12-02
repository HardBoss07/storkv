//! Latency histogram helpers.

/// Sorted latency samples in microseconds.
#[derive(Debug, Clone, Default)]
pub struct Histogram {
    sorted: Vec<u64>,
}

impl Histogram {
    /// Build a histogram from unsorted samples.
    pub fn from_samples(mut samples: Vec<u64>) -> Self {
        samples.sort_unstable();
        Self { sorted: samples }
    }

    /// Return the requested percentile in microseconds. `percent` is 0 to 100.
    pub fn percentile(&self, percent: u32) -> u64 {
        if self.sorted.is_empty() {
            return 0;
        }
        let last = self.sorted.len() - 1;
        let index = (last as u64 * u64::from(percent.min(100)) / 100) as usize;
        self.sorted[index]
    }

    /// Return the maximum sample in microseconds.
    pub fn max(&self) -> u64 {
        self.sorted.last().copied().unwrap_or(0)
    }

    /// Return the requested permille in microseconds.
    ///
    /// `permille` is 0 to 1000. A value of 999 gives the p99.9 latency.
    pub fn per_mille(&self, permille: u32) -> u64 {
        if self.sorted.is_empty() {
            return 0;
        }
        let last = self.sorted.len() - 1;
        let index = (last as u64 * u64::from(permille.min(1000)) / 1000) as usize;
        self.sorted[index]
    }

    /// Return the number of samples.
    pub const fn len(&self) -> usize {
        self.sorted.len()
    }

    /// Return true when the histogram is empty.
    pub const fn is_empty(&self) -> bool {
        self.sorted.is_empty()
    }
}
