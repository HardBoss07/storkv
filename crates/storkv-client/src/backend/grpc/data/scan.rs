use bytes::Bytes;
use storkv_proto::Response;

use super::GrpcBackend;
use crate::backend::grpc::pairs;
use crate::grpc::ScanRequest;
use crate::transport::ClientResult;

impl GrpcBackend {
    pub(super) async fn scan(
        &mut self,
        scope_id: u32,
        start_key: Option<Bytes>,
        end_key: Option<Bytes>,
        prefix: Vec<u8>,
    ) -> ClientResult<Response> {
        let reply = self
            .client
            .scan(ScanRequest {
                scope_id,
                start_key: start_key.map_or_default(|key| key.to_vec()),
                end_key: end_key.map_or_default(|key| key.to_vec()),
                prefix,
            })
            .await?
            .into_inner();
        Ok(Response::Scan(pairs(reply.pairs)))
    }
}
