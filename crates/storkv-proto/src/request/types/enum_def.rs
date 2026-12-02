//! Request enum and its wire opcode mapping.

use bytes::Bytes;
use std::time::Duration;

use super::{WireMergeOp, WireScopeOptions, WireTxMutation};

/// Request message in the `StorKV` native protocol.
///
/// Each variant maps to one opcode on the wire. The opcode table is in
/// `docs/crates/storkv-proto/wire_abi.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Request {
    /// Check that the server is reachable.
    Ping,
    /// Read one key from a scope.
    Get {
        /// Identifier of the target scope.
        scope_id: u32,
        /// User key to read.
        key: Bytes,
    },
    /// Read one key with its expiry metadata in one round trip.
    GetWithMeta {
        /// Identifier of the target scope.
        scope_id: u32,
        /// User key to read.
        key: Bytes,
    },
    /// Store one key/value pair.
    Put {
        /// Identifier of the target scope.
        scope_id: u32,
        /// User key to store.
        key: Bytes,
        /// Value bytes to store.
        val: Bytes,
    },
    /// Store one key/value pair with a relative time to live.
    PutWithTtl {
        /// Identifier of the target scope.
        scope_id: u32,
        /// User key to store.
        key: Bytes,
        /// Value bytes to store.
        val: Bytes,
        /// Lifetime from now until the key expires.
        ttl: Duration,
    },
    /// Conditionally store one key/value pair in one round trip.
    PutIf {
        /// Identifier of the target scope.
        scope_id: u32,
        /// User key to write.
        key: Bytes,
        /// Condition that the newest visible state must satisfy.
        condition: crate::WirePutCondition,
        /// Value bytes to store when the condition matches.
        val: Bytes,
        /// Lifetime from now until the key expires. `None` is permanent.
        ttl: Option<Duration>,
    },
    /// Delete one key.
    Delete {
        /// Identifier of the target scope.
        scope_id: u32,
        /// User key to delete.
        key: Bytes,
    },
    /// Delete every key in a half-open range.
    DeleteRange {
        /// Identifier of the target scope.
        scope_id: u32,
        /// Inclusive start key of the range.
        start_key: Bytes,
        /// Exclusive end key of the range.
        end_key: Bytes,
    },
    /// Apply a merge operand to one key.
    Merge {
        /// Identifier of the target scope.
        scope_id: u32,
        /// User key to merge.
        key: Bytes,
        /// Merge operand.
        op: WireMergeOp,
    },
    /// Read an ordered range. `None` bounds are open.
    Scan {
        /// Identifier of the target scope.
        scope_id: u32,
        /// Inclusive start key, or `None` for the first key.
        start_key: Option<Bytes>,
        /// Exclusive end key, or `None` for the last key.
        end_key: Option<Bytes>,
        /// Maximum live entries to return. `None` means no limit.
        limit: Option<u32>,
        /// Read keys from high to low when true.
        reverse: bool,
        /// Omit values when true.
        keys_only: bool,
    },
    /// Read every key that starts with a prefix.
    ScanPrefix {
        /// Identifier of the target scope.
        scope_id: u32,
        /// Prefix to match.
        prefix: Bytes,
        /// Maximum live entries to return. `None` means no limit.
        limit: Option<u32>,
        /// Read keys from high to low when true.
        reverse: bool,
        /// Omit values when true.
        keys_only: bool,
    },
    /// Begin a transaction and receive a read sequence number.
    TxBegin,
    /// Commit a transaction after optimistic read-set validation.
    TxCommit {
        /// Sequence number captured by `TxBegin`.
        read_seq: u64,
        /// Keys that the transaction read.
        read_set: Vec<(u32, Bytes)>,
        /// Pending mutations keyed by scope identifier and user key.
        write_set: Vec<((u32, Bytes), WireTxMutation)>,
    },
    /// Create a scope.
    CreateScope {
        /// Unique scope name.
        name: String,
        /// Scope configuration.
        options: WireScopeOptions,
    },
    /// Drop a scope and delete its data.
    DropScope {
        /// Name of the scope to drop.
        name: String,
    },
    /// Pin a snapshot at the current sequence number.
    CreateSnapshot {
        /// Unique snapshot name.
        name: String,
    },
    /// Release a pinned snapshot.
    UnpinSnapshot {
        /// Name of the snapshot to release.
        name: String,
    },
    /// Copy a consistent database image to a directory.
    Checkpoint {
        /// Destination directory path.
        dest_dir: String,
    },
    /// Run compaction immediately.
    Compact,
    /// Compact only the `SSTables` that overlap a half-open user-key range.
    CompactRange {
        /// Name of the scope to compact.
        scope: String,
        /// Inclusive start key, or `None` for an unbounded start.
        start: Option<Bytes>,
        /// Exclusive end key, or `None` for an unbounded end.
        end: Option<Bytes>,
    },
    /// Subscribe the connection to change events.
    WatchSubscribe,
    /// Resume change events after a sequence cursor.
    WatchFrom {
        /// Last sequence number that the subscriber has processed.
        from_seq: u64,
    },
    /// Read runtime counters.
    TelemetryQuery,
    /// Check database health.
    HealthCheck,
    /// Read rich administrative statistics.
    AdminStats,
    /// Run a full backup now. `wait == false` only wakes the background worker.
    TriggerBackup {
        /// Block until publication of the generation.
        wait: bool,
    },
    /// Read the live backup worker status.
    BackupStatus,
    /// Verify every archived generation, optionally as of `target_seq`.
    VerifyBackup {
        /// Sequence number to verify, or `None` for the newest state.
        target_seq: Option<u64>,
    },
    /// List archived backup generations.
    ListBackups,
    /// Fetch the visible version metadata of a key (exact TTL and sequence).
    KeyMeta {
        /// Identifier of the target scope.
        scope_id: u32,
        /// User key to inspect.
        key: Bytes,
    },
    /// Start a replication frame stream after a sequence cursor.
    ReplicationStart {
        /// Last sequence number that the replica has applied.
        from_seq: u64,
    },
    /// Select the consistency level for later data operations.
    ConfigureConsistency {
        /// Consistency level to apply.
        consistency: crate::Consistency,
    },
    /// Present the shared admin token on a native connection.
    AuthenticateAdmin {
        /// Token that the server compares with its configured admin token.
        token: String,
    },
}
