//! WebSocket transport: session loop and JSON-RPC framing.

pub mod json_rpc;
pub mod session;

pub use session::standalone_router;
pub(crate) use session::upgrade;
