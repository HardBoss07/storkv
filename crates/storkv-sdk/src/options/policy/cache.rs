const DEFAULT_MAX_CACHE_ENTRIES_PER_SCOPE: usize = 1024;

/// Configuration for the optional SDK read cache.
///
/// The cache is disabled by default. When enabled, each scope keeps a bounded
/// LRU map of point reads and a watch subscription that invalidates entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheOptions {
    /// Enable or disable client-side caching.
    pub enabled: bool,
    /// Maximum number of cached keys for each scope.
    pub max_entries_per_scope: usize,
}

impl Default for CacheOptions {
    fn default() -> Self {
        Self {
            enabled: false,
            max_entries_per_scope: DEFAULT_MAX_CACHE_ENTRIES_PER_SCOPE,
        }
    }
}

impl CacheOptions {
    /// Create disabled cache options.
    pub fn new() -> Self {
        Self::default()
    }

    /// Enable the cache.
    #[must_use]
    pub const fn enable(mut self) -> Self {
        self.enabled = true;
        self
    }

    /// Set the maximum number of cached keys for each scope.
    #[must_use]
    pub const fn max_entries_per_scope(mut self, max_entries_per_scope: usize) -> Self {
        self.max_entries_per_scope = max_entries_per_scope;
        self
    }
}
