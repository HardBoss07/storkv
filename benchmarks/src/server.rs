//! Network engine adapters for the four server transports.

mod http;
mod redis;

use std::sync::Arc;

use storkv_client::{ScopeHandle, SyncClient};
use storkv_proto::{WireDurability, WireRetention};

use crate::cli::{Args, Transport};
use crate::error::{BenchError, Result};
use crate::runner::Engine;

/// Build the network engine for the selected transport.
///
/// # Errors
///
/// Returns an error when the target is missing, the connection fails, or the
/// benchmark scope cannot be created.
pub fn engine(args: &Args) -> Result<Arc<dyn Engine>> {
    let target = args
        .target
        .as_deref()
        .ok_or_else(|| BenchError::Invalid("--target is required in server mode".into()))?;
    match args.transport {
        Transport::Native => {
            let client = SyncClient::connect(target)?;
            let scope = client.create_scope(
                "bench",
                WireDurability::StrictFsync,
                WireRetention::Permanent,
                None,
            )?;
            Ok(Arc::new(NativeEngine { client, scope }))
        }
        Transport::Http => Ok(Arc::new(http::HttpEngine::new(target))),
        Transport::Redis => Ok(Arc::new(redis::RedisEngine::new(target))),
        Transport::Etcd => Ok(Arc::new(http::EtcdEngine::new(target))),
    }
}

struct NativeEngine {
    client: SyncClient,
    scope: ScopeHandle,
}

impl Engine for NativeEngine {
    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        Ok(self
            .client
            .get(&self.scope, key)?
            .map(|value| value.to_vec()))
    }

    fn put(&self, key: &[u8], value: &[u8]) -> Result<()> {
        self.client.put(&self.scope, key, value)?;
        Ok(())
    }

    fn scan(&self, start: &[u8], end: &[u8]) -> Result<usize> {
        Ok(self.client.scan(&self.scope, Some(start), Some(end))?.len())
    }
}
