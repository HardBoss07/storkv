//! Data-plane calls for the asynchronous client.
//!
//! Each method sends one request for one scope and checks the reply variant.

mod point;
mod scan;
mod write;

use bytes::Bytes;

/// One key with its expiry metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyWithMeta {
    /// Value bytes.
    pub value: Bytes,
    /// Absolute Unix epoch milliseconds, `0` for a permanent key.
    pub expires_at_ms: u64,
    /// Sequence number of the visible version.
    pub seq: u64,
}

/// Options for a range or prefix scan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanOptions {
    /// Maximum live entries to return. `None` means no limit.
    pub limit: Option<u32>,
    /// Read keys from high to low when true.
    pub reverse: bool,
    /// Omit values when true.
    pub keys_only: bool,
}
