use bytes::Bytes;
use storkv_client::ScanOptions;
use storkv_proto::{Consistency, WireKeyMeta};

use crate::error::Result;
use crate::options::ScopeDefinition;

use super::{Conn, FetchedValue, ResolvedScope, embedded, remote};

impl Conn {
    pub(crate) async fn set_consistency(&self, consistency: Consistency) -> Result<()> {
        match self {
            Self::Embedded(_) => Ok(()),
            Self::Networked { client, .. } => remote::set_consistency(client, consistency).await,
        }
    }

    pub(crate) async fn get(&self, scope: &ResolvedScope, key: &[u8]) -> Result<Option<Bytes>> {
        match self {
            Self::Embedded(db) => embedded::get(db, scope, key).await,
            Self::Networked { client, .. } => remote::get(client, scope, key).await,
        }
    }

    pub(crate) async fn get_with_meta(
        &self,
        scope: &ResolvedScope,
        key: &[u8],
    ) -> Result<FetchedValue> {
        match self {
            Self::Embedded(db) => embedded::get_with_meta(db, scope, key).await,
            Self::Networked { client, .. } => remote::get_with_meta(client, scope, key).await,
        }
    }

    pub(crate) async fn key_meta(
        &self,
        scope: &ResolvedScope,
        key: &[u8],
    ) -> Result<Option<WireKeyMeta>> {
        match self {
            Self::Embedded(db) => embedded::key_meta(db, scope, key).await,
            Self::Networked { client, .. } => remote::key_meta(client, scope, key).await,
        }
    }

    pub(crate) async fn put(&self, scope: &ResolvedScope, key: &[u8], value: Bytes) -> Result<()> {
        match self {
            Self::Embedded(db) => embedded::put(db, scope, key, value).await,
            Self::Networked { client, .. } => remote::put(client, scope, key, value).await,
        }
    }

    pub(crate) async fn put_with_ttl(
        &self,
        scope: &ResolvedScope,
        key: &[u8],
        value: Bytes,
        ttl: std::time::Duration,
    ) -> Result<()> {
        match self {
            Self::Embedded(db) => embedded::put_with_ttl(db, scope, key, value, ttl).await,
            Self::Networked { client, .. } => {
                remote::put_with_ttl(client, scope, key, value, ttl).await
            }
        }
    }

    pub(crate) async fn put_if(
        &self,
        scope: &ResolvedScope,
        key: &[u8],
        condition: &storkv_core::PutCondition,
        value: Bytes,
        ttl: Option<std::time::Duration>,
    ) -> Result<storkv_core::PutIfResult> {
        match self {
            Self::Embedded(db) => embedded::put_if(db, scope, key, condition, value, ttl).await,
            Self::Networked { client, .. } => {
                remote::put_if(client, scope, key, condition, value, ttl).await
            }
        }
    }

    pub(crate) async fn merge(
        &self,
        scope: &ResolvedScope,
        key: &[u8],
        op: &storkv_core::MergeOp,
    ) -> Result<()> {
        match self {
            Self::Embedded(db) => embedded::merge(db, scope, key, op).await,
            Self::Networked { client, .. } => remote::merge(client, scope, key, op).await,
        }
    }

    pub(crate) async fn delete(&self, scope: &ResolvedScope, key: &[u8]) -> Result<()> {
        match self {
            Self::Embedded(db) => embedded::delete(db, scope, key).await,
            Self::Networked { client, .. } => remote::delete(client, scope, key).await,
        }
    }

    pub(crate) async fn scan_prefix_with_options(
        &self,
        scope: &ResolvedScope,
        prefix: &[u8],
        options: ScanOptions,
    ) -> Result<Vec<(Bytes, Bytes)>> {
        match self {
            Self::Embedded(db) => {
                embedded::scan_prefix_with_options(db, scope, prefix, options).await
            }
            Self::Networked { client, .. } => {
                remote::scan_prefix_with_options(client, scope, prefix, options).await
            }
        }
    }

    pub(crate) async fn scan_range_with_options(
        &self,
        scope: &ResolvedScope,
        start: Option<Bytes>,
        end: Option<Bytes>,
        options: ScanOptions,
    ) -> Result<Vec<(Bytes, Bytes)>> {
        match self {
            Self::Embedded(db) => {
                embedded::scan_range_with_options(db, scope, start, end, options).await
            }
            Self::Networked { client, .. } => {
                remote::scan_range_with_options(client, scope, start, end, options).await
            }
        }
    }

    pub(crate) async fn resolve_scope(&self, name: &str) -> Result<ResolvedScope> {
        match self {
            Self::Embedded(db) => embedded::resolve_scope(db, name).await,
            Self::Networked { client, backend } => {
                remote::resolve_scope(client, backend, name).await
            }
        }
    }

    pub(crate) async fn provision(&self, definition: &ScopeDefinition) -> Result<()> {
        match self {
            Self::Embedded(db) => embedded::provision(db, definition).await,
            Self::Networked { client, backend } => {
                remote::provision(client, backend, definition).await
            }
        }
    }
}
