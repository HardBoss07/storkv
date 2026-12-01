//! Watch subscriptions for one WebSocket session.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::extract::ws::WebSocket;
use storkv_proto::{Message, Response, WireChangeEvent};
use tokio::sync::mpsc;

use super::super::json_rpc;
use super::{Outbound, WATCH_POLL_INTERVAL, Watcher};
use crate::server::Server;
use crate::transports::http::json::code_for_wire_error;

pub(super) async fn send_watch_error(
    socket: &mut WebSocket,
    request_id: u64,
    error: storkv_proto::StorkvWireError,
    text: bool,
) -> bool {
    let outbound = if text {
        Outbound::Text(json_rpc::error(
            request_id,
            code_for_wire_error(&error),
            &error.to_string(),
        ))
    } else {
        let frame = Message::new_response(request_id, Response::Error(error)).encode();
        Outbound::Binary(frame.to_vec())
    };
    super::routing::send_outbound(socket, outbound)
        .await
        .is_ok()
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the caller transfers its server handle to the watcher"
)]
pub(super) fn start_watcher(
    server: Arc<Server>,
    request_id: u64,
    from_seq: Option<u64>,
    sender: mpsc::Sender<Outbound>,
) -> Result<Watcher, storkv_core::StorkvError> {
    let receiver = match from_seq {
        Some(seq) => server.db.watch_from(seq)?,
        None => server.db.watch()?,
    };
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);
    let handle = tokio::task::spawn_blocking(move || {
        while !stop_flag.load(Ordering::Relaxed) {
            match receiver.recv_timeout(WATCH_POLL_INTERVAL) {
                Ok(event) => {
                    let Some(event) = wire_change_event(event) else {
                        continue;
                    };
                    let frame = Message::new_response(request_id, Response::WatchEvent(event));
                    if sender
                        .try_send(Outbound::Binary(frame.encode().to_vec()))
                        .is_err()
                    {
                        break;
                    }
                }
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    Ok(Watcher { stop, handle })
}

fn wire_change_event(event: storkv_core::watch::ChangeEvent) -> Option<WireChangeEvent> {
    match event {
        storkv_core::watch::ChangeEvent::Put {
            scope_id,
            key,
            value,
            seq,
            expires_at_ms,
        } => Some(WireChangeEvent::Put {
            scope_id,
            key,
            value,
            seq,
            expires_at_ms,
        }),
        storkv_core::watch::ChangeEvent::Delete { scope_id, key, seq } => {
            Some(WireChangeEvent::Delete { scope_id, key, seq })
        }
        storkv_core::watch::ChangeEvent::DropScope { scope_id, seq } => {
            Some(WireChangeEvent::DropScope { scope_id, seq })
        }
        storkv_core::watch::ChangeEvent::InvalidateScope { scope_id, seq } => {
            Some(WireChangeEvent::InvalidateScope { scope_id, seq })
        }
        storkv_core::watch::ChangeEvent::Expired { scope_id, key, seq } => {
            Some(WireChangeEvent::Expired { scope_id, key, seq })
        }
        _ => None,
    }
}
