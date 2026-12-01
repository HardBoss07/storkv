use bytes::Bytes;
use storkv_client::AsyncClient;
use storkv_proto::Consistency;

use crate::error::{Result, SdkError};

use super::super::{ResolvedScope, wire_merge_op};

pub(crate) async fn set_consistency(client: &AsyncClient, consistency: Consistency) -> Result<()> {
    client
        .set_consistency(consistency)
        .await
        .map_err(SdkError::from)
}

pub(crate) async fn get(
    client: &AsyncClient,
    scope: &ResolvedScope,
    key: &[u8],
) -> Result<Option<Bytes>> {
    client
        .get(&scope.client_handle(), key)
        .await
        .map_err(SdkError::from)
}

pub(crate) async fn get_with_meta(
    client: &AsyncClient,
    scope: &ResolvedScope,
    key: &[u8],
) -> Result<super::super::FetchedValue> {
    let fetched = client
        .get_with_meta(&scope.client_handle(), key)
        .await
        .map_err(SdkError::from)?;
    Ok(super::super::FetchedValue {
        value: fetched.as_ref().map(|meta| meta.value.clone()),
        expires_at_ms: fetched.as_ref().map_or(0, |meta| meta.expires_at_ms),
    })
}

pub(crate) async fn key_meta(
    client: &AsyncClient,
    scope: &ResolvedScope,
    key: &[u8],
) -> Result<Option<storkv_proto::WireKeyMeta>> {
    client
        .key_meta(&scope.client_handle(), key)
        .await
        .map_err(SdkError::from)
}

pub(crate) async fn put(
    client: &AsyncClient,
    scope: &ResolvedScope,
    key: &[u8],
    value: Bytes,
) -> Result<()> {
    client
        .put(&scope.client_handle(), key, value)
        .await
        .map_err(SdkError::from)
}

pub(crate) async fn put_with_ttl(
    client: &AsyncClient,
    scope: &ResolvedScope,
    key: &[u8],
    value: Bytes,
    ttl: std::time::Duration,
) -> Result<()> {
    client
        .put_with_ttl(&scope.client_handle(), key, value, ttl)
        .await
        .map_err(SdkError::from)
}

pub(crate) async fn put_if(
    client: &AsyncClient,
    scope: &ResolvedScope,
    key: &[u8],
    condition: &storkv_core::PutCondition,
    value: Bytes,
    ttl: Option<std::time::Duration>,
) -> Result<storkv_core::PutIfResult> {
    let wire_condition = condition_to_wire(condition)?;
    let result = client
        .put_if(&scope.client_handle(), key, &wire_condition, value, ttl)
        .await
        .map_err(SdkError::from)?;
    match result {
        storkv_proto::WirePutIfResult::Applied { seq } => {
            Ok(storkv_core::PutIfResult::Applied { seq })
        }
        storkv_proto::WirePutIfResult::Conflict {
            current_seq,
            current_value,
        } => Ok(storkv_core::PutIfResult::Conflict {
            current_seq,
            current_value,
        }),
        _ => Err(SdkError::Unsupported("unknown put-if result".into())),
    }
}

fn condition_to_wire(
    condition: &storkv_core::PutCondition,
) -> Result<storkv_proto::WirePutCondition> {
    use storkv_core::PutCondition;
    Ok(match condition {
        PutCondition::Absent => storkv_proto::WirePutCondition::Absent,
        PutCondition::Present => storkv_proto::WirePutCondition::Present,
        PutCondition::ExpectedSeq(seq) => storkv_proto::WirePutCondition::ExpectedSeq(*seq),
        PutCondition::ExpectedValue(value) => {
            storkv_proto::WirePutCondition::ExpectedValue(value.clone())
        }
        _ => return Err(SdkError::Unsupported("unknown put condition".into())),
    })
}

pub(crate) async fn delete(client: &AsyncClient, scope: &ResolvedScope, key: &[u8]) -> Result<()> {
    client
        .delete(&scope.client_handle(), key)
        .await
        .map_err(SdkError::from)
}

pub(crate) async fn merge(
    client: &AsyncClient,
    scope: &ResolvedScope,
    key: &[u8],
    op: &storkv_core::MergeOp,
) -> Result<()> {
    let op = wire_merge_op(op)?;
    client
        .merge(&scope.client_handle(), key, op)
        .await
        .map_err(SdkError::from)
}

pub(crate) async fn scan_prefix_with_options(
    client: &AsyncClient,
    scope: &ResolvedScope,
    prefix: &[u8],
    options: storkv_client::ScanOptions,
) -> Result<Vec<(Bytes, Bytes)>> {
    client
        .scan_prefix_with_options(&scope.client_handle(), prefix, options)
        .await
        .map_err(SdkError::from)
}

pub(crate) async fn scan_range_with_options(
    client: &AsyncClient,
    scope: &ResolvedScope,
    start: Option<Bytes>,
    end: Option<Bytes>,
    options: storkv_client::ScanOptions,
) -> Result<Vec<(Bytes, Bytes)>> {
    client
        .scan_with_options(
            &scope.client_handle(),
            start.as_deref(),
            end.as_deref(),
            options,
        )
        .await
        .map_err(SdkError::from)
}
