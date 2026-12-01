use crate::error::Result;
use crate::scope::Scope;

use super::super::PoolConnection;

impl PoolConnection {
    /// Store one key/value pair in `scope`.
    ///
    /// # Errors
    ///
    /// Returns an error when the scope is unknown or the write fails.
    pub async fn put<K: AsRef<[u8]>, V: AsRef<[u8]>>(
        &self,
        scope: &Scope,
        key: K,
        value: V,
    ) -> Result<()> {
        let resolved = scope.resolve_via(self.conn()?).await?;
        self.conn()?
            .put(
                &resolved,
                key.as_ref(),
                bytes::Bytes::copy_from_slice(value.as_ref()),
            )
            .await
    }

    /// Store one key/value pair with a time to live.
    ///
    /// # Errors
    ///
    /// Returns an error when the scope is unknown or the write fails.
    pub async fn put_with_ttl<K: AsRef<[u8]>, V: AsRef<[u8]>>(
        &self,
        scope: &Scope,
        key: K,
        value: V,
        ttl: std::time::Duration,
    ) -> Result<()> {
        let resolved = scope.resolve_via(self.conn()?).await?;
        self.conn()?
            .put_with_ttl(
                &resolved,
                key.as_ref(),
                bytes::Bytes::copy_from_slice(value.as_ref()),
                ttl,
            )
            .await
    }

    /// Conditionally store one key/value pair in `scope`.
    ///
    /// # Errors
    ///
    /// Returns an error when the scope is unknown or the write fails.
    pub async fn put_if<K: AsRef<[u8]>, V: AsRef<[u8]>>(
        &self,
        scope: &Scope,
        key: K,
        condition: &storkv_core::PutCondition,
        value: V,
        ttl: Option<std::time::Duration>,
    ) -> Result<storkv_core::PutIfResult> {
        let resolved = scope.resolve_via(self.conn()?).await?;
        self.conn()?
            .put_if(
                &resolved,
                key.as_ref(),
                condition,
                bytes::Bytes::copy_from_slice(value.as_ref()),
                ttl,
            )
            .await
    }

    /// Delete one key from `scope`.
    ///
    /// # Errors
    ///
    /// Returns an error when the scope is unknown or the write fails.
    pub async fn delete<K: AsRef<[u8]>>(&self, scope: &Scope, key: K) -> Result<()> {
        let resolved = scope.resolve_via(self.conn()?).await?;
        self.conn()?.delete(&resolved, key.as_ref()).await
    }
}
