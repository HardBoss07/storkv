use crate::error::Result;
use crate::scope::Scope;
use storkv_client::ScanOptions;

use super::super::PoolConnection;

impl PoolConnection {
    /// Scan every key that starts with `prefix`.
    ///
    /// # Errors
    ///
    /// Returns an error when the scope is unknown or the scan fails.
    pub async fn scan_prefix<K: AsRef<[u8]>>(
        &self,
        scope: &Scope,
        prefix: K,
    ) -> Result<Vec<(bytes::Bytes, bytes::Bytes)>> {
        self.scan_prefix_with_options(scope, prefix, ScanOptions::default())
            .await
    }

    /// Scan every key that starts with `prefix` with scan options.
    ///
    /// # Errors
    ///
    /// Returns an error when the scope is unknown or the scan fails.
    pub async fn scan_prefix_with_options<K: AsRef<[u8]>>(
        &self,
        scope: &Scope,
        prefix: K,
        options: ScanOptions,
    ) -> Result<Vec<(bytes::Bytes, bytes::Bytes)>> {
        let resolved = scope.resolve_via(self.conn()?).await?;
        self.conn()?
            .scan_prefix_with_options(&resolved, prefix.as_ref(), options)
            .await
    }

    /// Scan a half-open key range in `scope`.
    ///
    /// # Errors
    ///
    /// Returns an error when the scope is unknown or the scan fails.
    pub async fn scan_range<K: AsRef<[u8]>>(
        &self,
        scope: &Scope,
        start: Option<K>,
        end: Option<K>,
    ) -> Result<Vec<(bytes::Bytes, bytes::Bytes)>> {
        self.scan_range_with_options(scope, start, end, ScanOptions::default())
            .await
    }

    /// Scan a half-open key range in `scope` with scan options.
    ///
    /// # Errors
    ///
    /// Returns an error when the scope is unknown or the scan fails.
    pub async fn scan_range_with_options<K: AsRef<[u8]>>(
        &self,
        scope: &Scope,
        start: Option<K>,
        end: Option<K>,
        options: ScanOptions,
    ) -> Result<Vec<(bytes::Bytes, bytes::Bytes)>> {
        let resolved = scope.resolve_via(self.conn()?).await?;
        let start = start.map(|bound| bytes::Bytes::copy_from_slice(bound.as_ref()));
        let end = end.map(|bound| bytes::Bytes::copy_from_slice(bound.as_ref()));
        self.conn()?
            .scan_range_with_options(&resolved, start, end, options)
            .await
    }
}
