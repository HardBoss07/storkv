use storkv_client::{AsyncClient, ClientError};
use storkv_proto::{StorkvWireError, WireDurability, WireRetention, WireScopeOptions};

use crate::error::{Result, SdkError};
use crate::options::ScopeDefinition;

use super::super::{NetworkedBackend, ResolvedScope};

pub(crate) async fn resolve_scope(
    client: &AsyncClient,
    backend: &NetworkedBackend,
    name: &str,
) -> Result<ResolvedScope> {
    let cached = backend.scopes.lock().await.get(name).copied();
    if let Some(scope_id) = cached {
        return Ok(ResolvedScope {
            scope_id,
            name: name.to_owned(),
        });
    }
    let scope_id = scope_id_from_admin(client, name).await?;
    backend.remember_scope(name, scope_id).await;
    Ok(ResolvedScope {
        scope_id,
        name: name.to_owned(),
    })
}

async fn scope_id_from_admin(client: &AsyncClient, name: &str) -> Result<u32> {
    let stats = client.admin_stats().await.map_err(SdkError::from)?;
    stats
        .scopes
        .iter()
        .find(|scope| scope.name == name)
        .map(|scope| scope.scope_id)
        .ok_or_else(|| SdkError::ScopeNotFound(name.to_owned()))
}

pub(crate) async fn provision(
    client: &AsyncClient,
    backend: &NetworkedBackend,
    definition: &ScopeDefinition,
) -> Result<()> {
    let durability = durability_to_wire(&definition.durability);
    let retention = retention_to_wire(&definition.retention);
    match client
        .create_scope_with_options(
            definition.name.clone(),
            WireScopeOptions {
                durability,
                retention,
                prefix_bloom_len: definition.prefix_bloom_len,
                min_ttl: definition.min_ttl,
                max_ttl: definition.max_ttl,
                allow_permanent: definition.allow_permanent,
                active_ttl_tracking: false,
            },
        )
        .await
    {
        Ok(handle) => {
            backend
                .remember_scope(&definition.name, handle.scope_id)
                .await;
            Ok(())
        }
        Err(ClientError::Server(StorkvWireError::ScopeAlreadyExists(_))) => {
            let scope_id = scope_id_from_admin(client, &definition.name).await?;
            backend.remember_scope(&definition.name, scope_id).await;
            Ok(())
        }
        Err(error) => Err(SdkError::from(error)),
    }
}

#[expect(
    clippy::match_same_arms,
    reason = "the core enum is non-exhaustive, so the wildcard arm must stay"
)]
const fn durability_to_wire(durability: &storkv_core::Durability) -> WireDurability {
    match durability {
        storkv_core::Durability::StrictFsync => WireDurability::StrictFsync,
        storkv_core::Durability::Buffered { sync_interval } => WireDurability::Buffered {
            sync_interval: *sync_interval,
        },
        _ => WireDurability::StrictFsync,
    }
}

#[expect(
    clippy::match_same_arms,
    reason = "the core enums are non-exhaustive, so the wildcard arms must stay"
)]
const fn retention_to_wire(retention: &storkv_core::Retention) -> WireRetention {
    match retention {
        storkv_core::Retention::Permanent => WireRetention::Permanent,
        storkv_core::Retention::Ttl {
            default_ttl,
            compaction_style,
        } => WireRetention::Ttl {
            default_ttl: *default_ttl,
            compaction_style: match compaction_style {
                storkv_core::CompactionStyle::Leveled => storkv_proto::WireCompactionStyle::Leveled,
                storkv_core::CompactionStyle::Fifo => storkv_proto::WireCompactionStyle::Fifo,
                _ => storkv_proto::WireCompactionStyle::Leveled,
            },
        },
        _ => WireRetention::Permanent,
    }
}
