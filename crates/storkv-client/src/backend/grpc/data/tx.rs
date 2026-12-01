use bytes::Bytes;
use storkv_proto::{Response, WireTxMutation};

use super::super::mutation_to_proto;
use super::GrpcBackend;
use crate::grpc::{self, ReadEntry};
use crate::transport::ClientResult;

impl GrpcBackend {
    #[expect(
        clippy::similar_names,
        reason = "parameter names match the protobuf wire field names"
    )]
    pub(super) async fn commit_tx(
        &mut self,
        read_seq: u64,
        read_set: Vec<(u32, Bytes)>,
        write_set: Vec<((u32, Bytes), WireTxMutation)>,
    ) -> ClientResult<Response> {
        let read_set = read_set
            .into_iter()
            .map(|(scope_id, key)| ReadEntry {
                scope_id,
                key: key.to_vec(),
            })
            .collect();
        let write_set = write_set
            .into_iter()
            .map(|((scope_id, key), mutation)| mutation_to_proto(scope_id, &key, mutation))
            .collect();
        let reply = self
            .client
            .commit(grpc::CommitRequest {
                read_seq,
                read_set,
                write_set,
            })
            .await?
            .into_inner();
        if reply.committed {
            Ok(Response::Empty)
        } else {
            Ok(Response::Error(
                storkv_proto::StorkvWireError::InvalidOperation(
                    "transaction was not committed".into(),
                ),
            ))
        }
    }
}
