//! Backend connections for embedded and networked pools.

use std::collections::HashMap;
use std::time::Instant;

use bytes::Bytes;
use storkv_client::AsyncClient;
use storkv_core::Db;
use tokio::sync::Mutex;

mod conn;
mod embedded;
mod remote;

use crate::error::Result;

/// Scope identifier resolved against one backend.
#[derive(Debug, Clone)]
pub(crate) struct ResolvedScope {
    pub(crate) scope_id: u32,
    pub(crate) name: String,
}

impl ResolvedScope {
    fn core_handle(&self) -> storkv_core::ScopeHandle {
        storkv_core::ScopeHandle {
            scope_id: self.scope_id,
            name: self.name.clone(),
        }
    }

    fn client_handle(&self) -> storkv_client::ScopeHandle {
        storkv_client::ScopeHandle {
            scope_id: self.scope_id,
            name: self.name.clone(),
        }
    }
}

/// One idle networked connection.
pub(crate) struct IdleClient {
    pub(crate) last_used: Instant,
    pub(crate) client: AsyncClient,
}

/// Shared state for a networked pool.
pub(crate) struct NetworkedBackend {
    pub(crate) uri: String,
    pub(crate) idle: Mutex<Vec<IdleClient>>,
    pub(crate) scopes: Mutex<HashMap<String, u32>>,
}

impl NetworkedBackend {
    pub(crate) fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            idle: Mutex::new(Vec::new()),
            scopes: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) async fn remember_scope(&self, name: &str, scope_id: u32) {
        self.scopes.lock().await.insert(name.to_owned(), scope_id);
    }
}

/// A checked-out backend connection.
pub(crate) enum Conn {
    Embedded(Db),
    Networked {
        client: AsyncClient,
        backend: std::sync::Arc<NetworkedBackend>,
    },
}

/// One key value with its absolute expiry.
pub(crate) struct FetchedValue {
    /// Value bytes, or `None` when the key is absent.
    pub(crate) value: Option<Bytes>,
    /// Absolute Unix epoch milliseconds, `0` for a permanent key.
    pub(crate) expires_at_ms: u64,
}

/// Convert a core merge operation to its wire form.
pub(crate) fn wire_merge_op(op: &storkv_core::MergeOp) -> Result<storkv_proto::WireMergeOp> {
    use storkv_core::MergeOp;
    Ok(match op {
        MergeOp::CounterAdd(delta) => storkv_proto::WireMergeOp::CounterAdd(*delta),
        MergeOp::Custom(operand) => storkv_proto::WireMergeOp::Custom(operand.clone()),
        MergeOp::AppendBytes { data, max_len } => storkv_proto::WireMergeOp::AppendBytes {
            data: data.clone(),
            max_len: max_len.map(|max_len| max_len as u64),
        },
        MergeOp::MaxI64(value) => storkv_proto::WireMergeOp::MaxI64(*value),
        MergeOp::MinI64(value) => storkv_proto::WireMergeOp::MinI64(*value),
        MergeOp::BitOr(bits) => storkv_proto::WireMergeOp::BitOr(*bits),
        MergeOp::BitAnd(bits) => storkv_proto::WireMergeOp::BitAnd(*bits),
        _ => {
            return Err(crate::SdkError::Unsupported(
                "unknown merge operator".into(),
            ));
        }
    })
}
