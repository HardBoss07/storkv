use std::time::Duration;

use storkv_core::{CompactionStyle, Durability, Retention};

/// Declarative definition of one scope.
#[derive(Debug, Clone)]
pub struct ScopeDefinition {
    /// Prefix Bloom filter size in bytes. `None` disables the filter.
    pub prefix_bloom_len: Option<usize>,
    /// Durability policy for commits in the scope.
    pub durability: Durability,
    /// Key retention policy for the scope.
    pub retention: Retention,
    /// Minimum allowed time to live. `None` disables the limit.
    pub min_ttl: Option<Duration>,
    /// Maximum allowed time to live. `None` disables the limit.
    pub max_ttl: Option<Duration>,
    /// Permit writes without an expiry.
    pub allow_permanent: bool,
    /// Unique scope name.
    pub name: String,
}

#[expect(
    clippy::match_same_arms,
    reason = "the core retention enum is non-exhaustive"
)]
impl ScopeDefinition {
    /// Create a permanent, strictly durable scope definition.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            durability: Durability::StrictFsync,
            prefix_bloom_len: None,
            retention: Retention::Permanent,
            min_ttl: None,
            max_ttl: None,
            allow_permanent: true,
            name: name.into(),
        }
    }

    /// Set the minimum allowed time to live.
    #[must_use]
    pub const fn with_min_ttl(mut self, min_ttl: Duration) -> Self {
        self.min_ttl = Some(min_ttl);
        self
    }

    /// Set the maximum allowed time to live.
    #[must_use]
    pub const fn with_max_ttl(mut self, max_ttl: Duration) -> Self {
        self.max_ttl = Some(max_ttl);
        self
    }

    /// Permit or reject writes without an expiry.
    #[must_use]
    pub const fn with_allow_permanent(mut self, allow_permanent: bool) -> Self {
        self.allow_permanent = allow_permanent;
        self
    }

    /// Set the durability policy.
    #[must_use]
    pub const fn with_durability(mut self, durability: Durability) -> Self {
        self.durability = durability;
        self
    }

    /// Set the prefix Bloom filter size in bytes.
    #[must_use]
    pub const fn with_prefix_bloom_len(mut self, prefix_bloom_len: usize) -> Self {
        self.prefix_bloom_len = Some(prefix_bloom_len);
        self
    }

    /// Replace the retention policy.
    #[must_use]
    pub const fn with_retention(mut self, retention: Retention) -> Self {
        self.retention = retention;
        self
    }

    /// Expire keys after `default_ttl` with the given compaction style.
    #[must_use]
    pub const fn with_ttl(
        mut self,
        default_ttl: Duration,
        compaction_style: CompactionStyle,
    ) -> Self {
        self.retention = Retention::Ttl {
            default_ttl,
            compaction_style,
        };
        self
    }

    /// Return the configured default TTL, if any.
    #[must_use]
    pub const fn default_ttl(&self) -> Option<Duration> {
        match self.retention {
            Retention::Ttl { default_ttl, .. } => Some(default_ttl),
            Retention::Permanent => None,
            _ => None,
        }
    }

    /// Return the configured compaction style, if any.
    #[must_use]
    pub const fn compaction_style(&self) -> Option<CompactionStyle> {
        match self.retention {
            Retention::Ttl {
                compaction_style, ..
            } => Some(compaction_style),
            Retention::Permanent => None,
            _ => None,
        }
    }
}
