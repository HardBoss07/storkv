use storkv_proto::{Response, WireScopeHandle, WireScopeOptions};

use super::super::scope_options;
use super::GrpcBackend;
use crate::grpc;
use crate::transport::ClientResult;

impl GrpcBackend {
    pub(super) async fn create_scope(
        &mut self,
        name: String,
        options: &WireScopeOptions,
    ) -> ClientResult<Response> {
        let reply = self
            .client
            .create_scope(grpc::CreateScopeRequest {
                name,
                options: Some(scope_options(options)),
            })
            .await?
            .into_inner();
        Ok(Response::Scope(WireScopeHandle {
            scope_id: reply.scope_id,
            name: reply.name,
        }))
    }
}
