use std::time::Duration;

const DEFAULT_MAX_RETRIES: u32 = 5;
const DEFAULT_BASE_DELAY_MS: u64 = 2;
const DEFAULT_MAX_DELAY_MS: u64 = 250;
const MAX_BACKOFF_SHIFT: u32 = 16;

/// Retry policy for closure-based OCC transactions.
#[derive(Debug, Clone)]
pub struct RetryPolicy {
    /// Add random jitter to each backoff delay.
    pub jitter: bool,
    /// Maximum number of retries after the first attempt.
    pub max_retries: u32,
    /// Delay before the first retry.
    pub base_delay: Duration,
    /// Upper bound for the exponential backoff delay.
    pub max_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            jitter: true,
            max_retries: DEFAULT_MAX_RETRIES,
            base_delay: Duration::from_millis(DEFAULT_BASE_DELAY_MS),
            max_delay: Duration::from_millis(DEFAULT_MAX_DELAY_MS),
        }
    }
}

impl RetryPolicy {
    /// Create a policy that never retries.
    pub const fn none() -> Self {
        Self {
            jitter: false,
            max_retries: 0,
            base_delay: Duration::from_millis(0),
            max_delay: Duration::from_millis(0),
        }
    }

    /// Set the maximum number of retries.
    #[must_use]
    pub const fn with_max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    /// Set the first backoff delay.
    #[must_use]
    pub const fn with_base_delay(mut self, base_delay: Duration) -> Self {
        self.base_delay = base_delay;
        self
    }

    /// Set the maximum backoff delay.
    #[must_use]
    pub const fn with_max_delay(mut self, max_delay: Duration) -> Self {
        self.max_delay = max_delay;
        self
    }

    /// Enable or disable jitter.
    #[must_use]
    pub const fn with_jitter(mut self, jitter: bool) -> Self {
        self.jitter = jitter;
        self
    }

    pub(crate) fn delay(&self, attempt: u32) -> Duration {
        let factor = 1u32
            .checked_shl(attempt.min(MAX_BACKOFF_SHIFT))
            .unwrap_or(u32::MAX);
        let base = self.base_delay.saturating_mul(factor);
        let capped = if self.max_delay.is_zero() {
            base
        } else {
            base.min(self.max_delay)
        };
        if !self.jitter || capped.is_zero() {
            return capped;
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.subsec_nanos());
        let spread = capped.as_nanos() / 2;
        let offset = u128::from(nanos) % spread.max(1);
        Duration::from_nanos(u64::try_from(offset).unwrap_or(u64::MAX))
    }
}
