use bytes::Bytes;
use storkv_proto::Response;

use super::GrpcBackend;
use crate::grpc::{GetRequest, PutRequest};
use crate::transport::ClientResult;

impl GrpcBackend {
    pub(super) async fn get(&mut self, scope_id: u32, key: Bytes) -> ClientResult<Response> {
        let reply = self
            .client
            .get(GetRequest {
                scope_id,
                key: key.to_vec(),
            })
            .await?
            .into_inner();
        Ok(Response::Value(
            reply.found.then(|| Bytes::from(reply.value)),
        ))
    }

    pub(super) async fn get_with_meta(
        &mut self,
        scope_id: u32,
        key: Bytes,
    ) -> ClientResult<Response> {
        let reply = self
            .client
            .get(GetRequest {
                scope_id,
                key: key.to_vec(),
            })
            .await?
            .into_inner();
        Ok(Response::ValueWithMeta {
            value: reply.found.then(|| Bytes::from(reply.value)),
            expires_at_ms: reply.expires_at_ms,
            seq: reply.seq,
        })
    }

    pub(super) async fn put(
        &mut self,
        scope_id: u32,
        key: Bytes,
        value: Bytes,
        ttl_ms: u64,
    ) -> ClientResult<()> {
        self.client
            .put(PutRequest {
                scope_id,
                key: key.to_vec(),
                value: value.to_vec(),
                ttl_ms,
            })
            .await?;
        Ok(())
    }
}
