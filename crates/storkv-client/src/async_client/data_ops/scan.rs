use bytes::Bytes;
use storkv_proto::{Request, Response};

use crate::async_client::{AsyncClient, unexpected_response};
use crate::transport::{ClientResult, ScopeHandle};

use super::ScanOptions;

impl AsyncClient {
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
