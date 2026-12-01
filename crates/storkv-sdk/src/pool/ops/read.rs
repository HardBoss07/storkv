use crate::error::Result;
use crate::scope::Scope;
use crate::transaction::Transaction;

use super::super::PoolConnection;

impl PoolConnection {
    /// Set the consistency level on this connection's server.
    ///
    /// # Errors
    ///
    /// Returns an error when the request fails.
    pub async fn set_consistency(&self, consistency: storkv_proto::Consistency) -> Result<()> {
        self.conn()?.set_consistency(consistency).await
    }

    /// Begin an explicit transaction on this connection.
    ///
    /// # Errors
    ///
    /// Returns an error when the backend cannot start a transaction.
    pub async fn begin(self) -> Result<Transaction> {
        Transaction::begin(self).await
    }

    /// Read one key from `scope`.
    ///
    /// # Errors
    ///
    /// Returns an error when the scope is unknown or the read fails.
    pub async fn get<K: AsRef<[u8]>>(&self, scope: &Scope, key: K) -> Result<Option<bytes::Bytes>> {
        let resolved = scope.resolve_via(self.conn()?).await?;
        self.conn()?.get(&resolved, key.as_ref()).await
    }

    /// Read one key and its absolute expiry in one round trip.
    ///
    /// # Errors
    ///
    /// Returns an error when the scope is unknown or the read fails.
    pub(crate) async fn get_with_meta<K: AsRef<[u8]>>(
        &self,
        scope: &Scope,
        key: K,
    ) -> Result<crate::backend::FetchedValue> {
        let resolved = scope.resolve_via(self.conn()?).await?;
        self.conn()?.get_with_meta(&resolved, key.as_ref()).await
    }

    /// Fetch the visible-version metadata (absolute expiry and sequence) of a
    /// key. `None` means the key does not exist.
    ///
    /// # Errors
    ///
    /// Returns an error when the scope is unknown or the read fails.
    pub async fn key_meta<K: AsRef<[u8]>>(
        &self,
        scope: &Scope,
        key: K,
    ) -> Result<Option<storkv_proto::WireKeyMeta>> {
        let resolved = scope.resolve_via(self.conn()?).await?;
        self.conn()?.key_meta(&resolved, key.as_ref()).await
    }
}
