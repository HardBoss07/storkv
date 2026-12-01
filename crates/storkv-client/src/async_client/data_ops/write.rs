use bytes::Bytes;
use storkv_proto::{Request, WireMergeOp};

use crate::async_client::{AsyncClient, expect_empty};
use crate::transport::{ClientResult, ScopeHandle};

impl AsyncClient {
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
}
