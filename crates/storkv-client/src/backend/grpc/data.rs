//! Data-plane request handling for the gRPC backend.

mod merge;
mod point;
mod scan;
mod scope;
mod tx;

use storkv_proto::{Request, Response};

use super::GrpcBackend;
use super::telemetry;
use crate::grpc::{self, Empty, MergeRequest, ScopeRef};
use crate::transport::{ClientError, ClientResult};
use merge::merge_op_to_proto;

impl GrpcBackend {
    pub(super) async fn handle_data(&mut self, request: Request) -> ClientResult<Response> {
        let response = match request {
            Request::Ping => Response::Pong,
            Request::HealthCheck => Response::HealthOk,
            Request::TelemetryQuery => Response::Telemetry(telemetry(
                self.client.telemetry(Empty {}).await?.into_inner(),
            )),
            Request::Get { scope_id, key } => self.get(scope_id, key).await?,
            Request::GetWithMeta { scope_id, key } => self.get_with_meta(scope_id, key).await?,
            Request::Put { scope_id, key, val } => {
                self.put(scope_id, key, val, 0).await?;
                Response::Empty
            }
            Request::PutWithTtl {
                scope_id,
                key,
                val,
                ttl,
            } => {
                self.put(scope_id, key, val, ttl.as_millis() as u64).await?;
                Response::Empty
            }
            Request::Delete { scope_id, key } => {
                self.client
                    .delete(grpc::DeleteRequest {
                        scope_id,
                        key: key.to_vec(),
                    })
                    .await?;
                Response::Empty
            }
            Request::DeleteRange {
                scope_id,
                start_key,
                end_key,
            } => {
                self.client
                    .delete_range(grpc::DeleteRangeRequest {
                        scope_id,
                        start_key: start_key.to_vec(),
                        end_key: end_key.to_vec(),
                    })
                    .await?;
                Response::Empty
            }
            Request::Merge { scope_id, key, op } => {
                self.client
                    .merge(MergeRequest {
                        scope_id,
                        key: key.to_vec(),
                        op: Some(merge_op_to_proto(op)),
                        ..MergeRequest::default()
                    })
                    .await?;
                Response::Empty
            }
            Request::Scan {
                scope_id,
                start_key,
                end_key,
                ..
            } => self.scan(scope_id, start_key, end_key, Vec::new()).await?,
            Request::ScanPrefix {
                scope_id, prefix, ..
            } => self.scan(scope_id, None, None, prefix.to_vec()).await?,
            Request::TxBegin => {
                let reply = self.client.begin_tx(Empty {}).await?.into_inner();
                Response::TxStarted {
                    read_seq: reply.read_seq,
                }
            }
            Request::TxCommit {
                read_seq,
                read_set,
                write_set,
            } => self.commit_tx(read_seq, read_set, write_set).await?,
            Request::CreateScope { name, options } => self.create_scope(name, &options).await?,
            Request::DropScope { name } => {
                self.client
                    .drop_scope(ScopeRef { scope_id: 0, name })
                    .await?;
                Response::Empty
            }
            _ => {
                return Err(ClientError::Unsupported(
                    "request is not supported over gRPC".into(),
                ));
            }
        };
        Ok(response)
    }
}
