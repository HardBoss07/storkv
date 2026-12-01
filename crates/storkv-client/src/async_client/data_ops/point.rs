use bytes::Bytes;
use storkv_proto::{Request, Response};

use crate::async_client::{AsyncClient, unexpected_response};
use crate::transport::{ClientResult, ScopeHandle};

use super::KeyWithMeta;

impl AsyncClient {
    /// Read one key. `None` means the key does not exist.
    ///
    /// # Errors
    ///
    /// Returns [`crate::ClientError::Server`] when the scope is unknown.
    /// Returns [`crate::ClientError::Protocol`] when the reply is not a value.
    /// Returns [`crate::ClientError::Io`] or [`crate::ClientError::Http`] when the send fails.
    pub async fn get<K: AsRef<[u8]>>(
        &self,
        scope: &ScopeHandle,
        key: K,
    ) -> ClientResult<Option<Bytes>> {
        match self
            .send_request(Request::Get {
                scope_id: scope.scope_id,
                key: Bytes::copy_from_slice(key.as_ref()),
            })
            .await?
        {
            Response::Value(value) => Ok(value),
            other => Err(unexpected_response(&other)),
        }
    }

    /// Read one key and its expiry metadata in one round trip.
    ///
    /// # Errors
    ///
    /// Returns [`crate::ClientError::Server`] when the scope is unknown.
    /// Returns [`crate::ClientError::Protocol`] when the reply is not a value.
    /// Returns [`crate::ClientError::Io`] or [`crate::ClientError::Http`] when the send fails.
    pub async fn get_with_meta<K: AsRef<[u8]>>(
        &self,
        scope: &ScopeHandle,
        key: K,
    ) -> ClientResult<Option<KeyWithMeta>> {
        match self
            .send_request(Request::GetWithMeta {
                scope_id: scope.scope_id,
                key: Bytes::copy_from_slice(key.as_ref()),
            })
            .await?
        {
            Response::ValueWithMeta {
                value: Some(value),
                expires_at_ms,
                seq,
            } => Ok(Some(KeyWithMeta {
                value,
                expires_at_ms,
                seq,
            })),
            Response::ValueWithMeta { value: None, .. } => Ok(None),
            other => Err(unexpected_response(&other)),
        }
    }

    /// Return true when the key exists.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`AsyncClient::get`].
    pub async fn exists<K: AsRef<[u8]>>(&self, scope: &ScopeHandle, key: K) -> ClientResult<bool> {
        Ok(self.get(scope, key).await?.is_some())
    }

    /// Read one key and restart its time to live.
    ///
    /// The read and the write use two requests. A concurrent writer can change
    /// the value between them.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`AsyncClient::get`] or [`AsyncClient::put_with_ttl`].
    pub async fn get_and_touch<K: AsRef<[u8]>>(
        &self,
        scope: &ScopeHandle,
        key: K,
        ttl: std::time::Duration,
    ) -> ClientResult<Option<Bytes>> {
        let Some(value) = self.get(scope, key.as_ref()).await? else {
            return Ok(None);
        };
        self.put_with_ttl(scope, key, value.clone(), ttl).await?;
        Ok(Some(value))
    }
}
