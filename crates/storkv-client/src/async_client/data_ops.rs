//! Data-plane calls for the asynchronous client.
//!
//! Each method sends one request for one scope and checks the reply variant.

use bytes::Bytes;
use storkv_proto::{Request, Response, WireMergeOp};

use crate::transport::{ClientResult, ScopeHandle};

use super::{AsyncClient, expect_empty, unexpected_response};

/// One key with its expiry metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyWithMeta {
    /// Value bytes.
    pub value: Bytes,
    /// Absolute Unix epoch milliseconds, `0` for a permanent key.
    pub expires_at_ms: u64,
    /// Sequence number of the visible version.
    pub seq: u64,
}

/// Options for a range or prefix scan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanOptions {
    /// Maximum live entries to return. `None` means no limit.
    pub limit: Option<u32>,
    /// Read keys from high to low when true.
    pub reverse: bool,
    /// Omit values when true.
    pub keys_only: bool,
}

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

    /// Store one key/value pair.
    ///
    /// # Errors
    ///
    /// Returns [`crate::ClientError::Server`] when the write is rejected.
    /// Returns [`crate::ClientError::Protocol`] when the reply is not empty.
    /// Returns [`crate::ClientError::Io`] or [`crate::ClientError::Http`] when the send fails.
    pub async fn put<K: AsRef<[u8]>, V: AsRef<[u8]>>(
        &self,
        scope: &ScopeHandle,
        key: K,
        val: V,
    ) -> ClientResult<()> {
        expect_empty(
            &self
                .send_request(Request::Put {
                    scope_id: scope.scope_id,
                    key: Bytes::copy_from_slice(key.as_ref()),
                    val: Bytes::copy_from_slice(val.as_ref()),
                })
                .await?,
        )
    }

    /// Store one key/value pair with a time to live.
    ///
    /// # Errors
    ///
    /// Returns [`crate::ClientError::Server`] when the write is rejected.
    /// Returns [`crate::ClientError::Protocol`] when the reply is not empty.
    /// Returns [`crate::ClientError::Io`] or [`crate::ClientError::Http`] when the send fails.
    pub async fn put_with_ttl<K: AsRef<[u8]>, V: AsRef<[u8]>>(
        &self,
        scope: &ScopeHandle,
        key: K,
        val: V,
        ttl: std::time::Duration,
    ) -> ClientResult<()> {
        expect_empty(
            &self
                .send_request(Request::PutWithTtl {
                    scope_id: scope.scope_id,
                    key: Bytes::copy_from_slice(key.as_ref()),
                    val: Bytes::copy_from_slice(val.as_ref()),
                    ttl,
                })
                .await?,
        )
    }

    /// Delete one key.
    ///
    /// # Errors
    ///
    /// Returns [`crate::ClientError::Server`] when the delete is rejected.
    /// Returns [`crate::ClientError::Protocol`] when the reply is not empty.
    /// Returns [`crate::ClientError::Io`] or [`crate::ClientError::Http`] when the send fails.
    pub async fn delete<K: AsRef<[u8]>>(&self, scope: &ScopeHandle, key: K) -> ClientResult<()> {
        expect_empty(
            &self
                .send_request(Request::Delete {
                    scope_id: scope.scope_id,
                    key: Bytes::copy_from_slice(key.as_ref()),
                })
                .await?,
        )
    }

    /// Delete a half-open key range.
    ///
    /// # Errors
    ///
    /// Returns [`crate::ClientError::Server`] when the delete is rejected.
    /// Returns [`crate::ClientError::Protocol`] when the reply is not empty.
    /// Returns [`crate::ClientError::Io`] or [`crate::ClientError::Http`] when the send fails.
    pub async fn delete_range<K: AsRef<[u8]>>(
        &self,
        scope: &ScopeHandle,
        start_key: K,
        end_key: K,
    ) -> ClientResult<()> {
        expect_empty(
            &self
                .send_request(Request::DeleteRange {
                    scope_id: scope.scope_id,
                    start_key: Bytes::copy_from_slice(start_key.as_ref()),
                    end_key: Bytes::copy_from_slice(end_key.as_ref()),
                })
                .await?,
        )
    }

    /// Apply a merge operand to one key.
    ///
    /// # Errors
    ///
    /// Returns [`crate::ClientError::Server`] when the merge is rejected.
    /// Returns [`crate::ClientError::Protocol`] when the reply is not empty.
    /// Returns [`crate::ClientError::Io`] or [`crate::ClientError::Http`] when the send fails.
    pub async fn merge<K: AsRef<[u8]>>(
        &self,
        scope: &ScopeHandle,
        key: K,
        op: WireMergeOp,
    ) -> ClientResult<()> {
        expect_empty(
            &self
                .send_request(Request::Merge {
                    scope_id: scope.scope_id,
                    key: Bytes::copy_from_slice(key.as_ref()),
                    op,
                })
                .await?,
        )
    }

    /// Read an ordered key range. `None` bounds are open.
    ///
    /// # Errors
    ///
    /// Returns [`crate::ClientError::Server`] when the scope is unknown.
    /// Returns [`crate::ClientError::Protocol`] when the reply is not a scan result.
    /// Returns [`crate::ClientError::Io`] or [`crate::ClientError::Http`] when the send fails.
    pub async fn scan<K: AsRef<[u8]>>(
        &self,
        scope: &ScopeHandle,
        start_key: Option<K>,
        end_key: Option<K>,
    ) -> ClientResult<Vec<(Bytes, Bytes)>> {
        self.scan_with_options(scope, start_key, end_key, ScanOptions::default())
            .await
    }

    /// Read an ordered key range with scan options.
    ///
    /// # Errors
    ///
    /// Returns [`crate::ClientError::Server`] when the scope is unknown.
    /// Returns [`crate::ClientError::Protocol`] when the reply is not a scan result.
    /// Returns [`crate::ClientError::Io`] or [`crate::ClientError::Http`] when the send fails.
    pub async fn scan_with_options<K: AsRef<[u8]>>(
        &self,
        scope: &ScopeHandle,
        start_key: Option<K>,
        end_key: Option<K>,
        options: ScanOptions,
    ) -> ClientResult<Vec<(Bytes, Bytes)>> {
        match self
            .send_request(Request::Scan {
                scope_id: scope.scope_id,
                start_key: start_key.map(|bound| Bytes::copy_from_slice(bound.as_ref())),
                end_key: end_key.map(|bound| Bytes::copy_from_slice(bound.as_ref())),
                limit: options.limit,
                reverse: options.reverse,
                keys_only: options.keys_only,
            })
            .await?
        {
            Response::Scan(entries) => Ok(entries),
            other => Err(unexpected_response(&other)),
        }
    }

    /// Read every key with the given prefix.
    ///
    /// # Errors
    ///
    /// Returns [`crate::ClientError::Server`] when the scope is unknown.
    /// Returns [`crate::ClientError::Protocol`] when the reply is not a scan result.
    /// Returns [`crate::ClientError::Io`] or [`crate::ClientError::Http`] when the send fails.
    pub async fn scan_prefix<K: AsRef<[u8]>>(
        &self,
        scope: &ScopeHandle,
        prefix: K,
    ) -> ClientResult<Vec<(Bytes, Bytes)>> {
        self.scan_prefix_with_options(scope, prefix, ScanOptions::default())
            .await
    }

    /// Read every key with a prefix and scan options.
    ///
    /// # Errors
    ///
    /// Returns [`crate::ClientError::Server`] when the scope is unknown.
    /// Returns [`crate::ClientError::Protocol`] when the reply is not a scan result.
    /// Returns [`crate::ClientError::Io`] or [`crate::ClientError::Http`] when the send fails.
    pub async fn scan_prefix_with_options<K: AsRef<[u8]>>(
        &self,
        scope: &ScopeHandle,
        prefix: K,
        options: ScanOptions,
    ) -> ClientResult<Vec<(Bytes, Bytes)>> {
        match self
            .send_request(Request::ScanPrefix {
                scope_id: scope.scope_id,
                prefix: Bytes::copy_from_slice(prefix.as_ref()),
                limit: options.limit,
                reverse: options.reverse,
                keys_only: options.keys_only,
            })
            .await?
        {
            Response::Scan(entries) => Ok(entries),
            other => Err(unexpected_response(&other)),
        }
    }
}
