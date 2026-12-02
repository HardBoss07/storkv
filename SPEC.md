# StorKV Architecture & Guarantees Specification (v1.0)

## 1. System Overview

StorKV is an embeddable and network-capable Log-Structured Merge-tree (LSM) key-value storage engine written in Rust. It elevates logical scope isolation, expiration, atomic cross-scope transactions, reactive change streams, and crash consistency from fragile application-layer patterns into core storage primitives.

### Design Principles

- **Explicit Configuration over Implicit Magic:** Every scope declares its durability, retention, and compaction behavior explicitly at creation time.
- **Zero-Allocation Hot Paths:** Internal keys, block slices, and wire frames rely on reference-counted byte buffers (`bytes::Bytes`) and prefix compression.
- **Crash-First Engineering:** Every persistent mutation carries `CRC32C` checksums and commits through atomic POSIX file replacement semantics.

---

## 2. Core Invariants

### 2.1 Scoped Column Families over a Shared Atomic WAL

- **Storage Isolation:** Each scope (e.g., `sessions`, `jobs`, `metadata`) owns an independent active `MemTable`, immutable flush queue, `SSTable` hierarchy (`L0` through `L6`), and compaction worker state.
- **Atomicity Across Scopes:** All scopes share a single segmented Write-Ahead Log (`wal/`). The engine serializes a `WriteBatch` or `Transaction` that mutates keys across multiple scopes into one checksummed WAL frame. That frame has one contiguous sequence range, which guarantees all-or-nothing durability across scope boundaries.
- **O(1) Scope & Range Drops:** A scope drop (`db.drop_scope("sessions")`) writes a `DropScope` record to the WAL and `MANIFEST`. The record hides all keys at `seq <= drop_seq` without a scan of individual records. Compaction reclaims orphaned `.sst` files asynchronously.
- **Bounded Scope Count:** One database holds at most 1024 scopes (`storkv_core::MAX_SCOPES`). A creation request above this limit returns `StorkvError::InvalidOperation`.
- **Logical Namespaces, Not Security Tenants:** A scope isolates data layout. It does not isolate access. The network API has no per-scope authorization. Any client on a listener can address any scope ID on that listener. Put separate tenants on separate servers, listeners, or reverse-proxy rules.

### 2.2 MVCC Snapshot Isolation, OCC & Merge Resolution

- **Monotonic Sequence Numbers:** The engine maintains a global atomic `u64` sequence counter (`last_visible_seq`). Every individual operation within a committed batch receives a strictly increasing sequence number.
- **Lock-Free Snapshot Reads & Read-Your-Own-Writes:**
  - Calling `db.begin_tx()` or `db.snapshot()` captures `read_seq = last_visible_seq.load(Acquire)`.
  - `tx.get()` and `tx.scan()` first inspect the transaction's local `WriteSet`, so transactions observe their own uncommitted mutations. They then merge results from the active `MemTable`, immutable `MemTable`s, and `SSTable`s at `seq <= read_seq`. The engine filters out entries with `expires_at_ms != 0 && expires_at_ms <= now_ms`.
- **Optimistic Conflict Detection:**
  - Transactions buffer writes locally in a thread-local `WriteSet` and record every read key `(scope_id, user_key)` in a `ReadSet`.
  - At `tx.commit()`, the single-writer commit coordinator acquires the commit lock. For every key in `ReadSet`, it verifies that the latest committed version in the engine has `latest_seq <= tx.read_seq`.
  - If any key in `ReadSet` changed after `tx.read_seq`, `tx.commit()` aborts without writing to the WAL and returns `Err(StorkvError::WriteConflict)`.
  - Blind writes (`put`, `delete`, `merge` without prior reads) bypass conflict checks and serialize linearly in commit order.
- **Read-Modify-Write (`MergeOperator`) Resolution:**
  - `Merge` operations append a `MergeOperand` record without reading existing state first.
  - During reads, the iterator collects contiguous `MergeOperand`s from newest to oldest until it hits a base `Value`, `Tombstone`, `RangeTombstone`, or key end. It then invokes `MergeOperator::full_merge` to materialize the final value.
  - During compaction, `MergeOperator::partial_merge` folds adjacent `MergeOperand`s strictly below `gc_safe_seq`.

### 2.3 Resumable Watch Cursors

- **Cursor Replay:** `Db::watch_scope_from(scope, from_seq)` first replays retained WAL operations with `seq > from_seq`, then attaches the subscriber to live events. The commit lock makes the replay-to-live transition gapless.
- **Cursor Expiry:** A cursor that is older than the retained WAL history fails with `StorkvError::WatchCursorExpired { requested, oldest_available }`. The caller resubscribes from `oldest_available` or performs a full rescan.
- **Bounded Replay:** A resume request accepts at most 1024 events and 16 MiB of payload. A larger replay fails with `StorkvError::ReplayBudgetExceeded`.
- **Bounded Queues:** Each subscriber has a queue of 1024 events. A non-blocking broadcast removes a subscriber whose queue is full. The registry accepts at most 1024 subscribers and returns `StorkvError::TooManySubscribers` above that limit.
- **Wire Cursor:** The native request `WatchFrom { from_seq }` (opcode `26`) and the gRPC `WatchRequest.from_seq` field expose the same contract over the network.

### 2.4 WAL-Pinning Mitigation

Because multiple scopes share one WAL, a low-throughput scope (e.g., `config`) could retain an unflushed `MemTable` holding a low `oldest_unflushed_seq`, preventing the engine from recycling old WAL segments while a high-throughput scope (e.g., `sessions`) churns gigabytes of data.

StorKV enforces two bounded WAL watermarks:

1. **Byte Lag Watermark (`max_wal_pin_bytes`, default `64 MiB`):** The engine checks `current_wal_offset - min_unflushed_wal_offset > max_wal_pin_bytes`. When the check is true, the flush scheduler identifies the scope with the lowest `oldest_unflushed_seq`. It then forces an immediate minor flush of that active `MemTable`.
2. **Time Lag Watermark (`max_wal_pin_age`, default `60s`):** The scheduler schedules a background flush for any unflushed `MemTable` older than `max_wal_pin_age` with pending writes. This bounds recovery replay time and disk usage.

### 2.5 Compaction Garbage Collection Floor

Background compaction preserves historical versions only down to `gc_safe_seq`, defined as:

```text
gc_safe_seq = min(
    oldest_active_tx_read_seq,
    oldest_pinned_named_snapshot_seq,
    oldest_active_watch_cursor_seq
)
```

Any overwritten or deleted version with `seq < gc_safe_seq` is dropped during compaction. Compaction purges expired TTL entries (`expires_at_ms != 0 && expires_at_ms <= compaction_start_ms`) unconditionally without emitting tombstones.

---

## 3. Scope Presets & Configuration Matrix

Every scope is configured via a `ScopeOptions` struct or built-in preset at creation time.

### 3.1 Durability Modes (`Durability`)

| Mode                                     | Commit Behavior                                                                                                                                                       | Crash Guarantee                                                                                            |
| :--------------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------- | :--------------------------------------------------------------------------------------------------------- |
| `Durability::StrictFsync`                | Leader thread in the Group Commit queue writes the batch to the active `.wal` file and calls `fdatasync()` before unblocking waiting writers.                         | **Zero acknowledged data loss** on `SIGKILL`, kernel panic, or sudden power cut.                           |
| `Durability::Buffered { sync_interval }` | Writes batch bytes to the OS page cache (`write_all`) and acknowledges immediately. A background flusher calls `fdatasync()` every `sync_interval` (default `100ms`). | **Zero loss on process crash (`SIGKILL`)**; bounded loss up to `sync_interval` only on full OS/power loss. |

- **Cross-Scope Durability Precedence:** A single `WriteBatch` or `Transaction` can mutate multiple scopes that have different durability modes. The batch then executes with the strictest durability of all touched scopes; `Durability::StrictFsync` overrides `Durability::Buffered`.

### 3.2 Retention Modes (`Retention`)

| Mode                                               | Compaction & Expiration Behavior                                                                                                                                                                | Target Workload                                              |
| :------------------------------------------------- | :---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | :----------------------------------------------------------- |
| `Retention::Permanent`                             | Keys never expire unless explicitly deleted or given a per-key TTL (`put_with_ttl`). Uses **Leveled Compaction** (`L1..L6`, 10x size ratio per level) to minimize read and space amplification. | User accounts, configuration, metadata, ledger state.        |
| `Retention::Ttl { default_ttl, compaction_style }` | Assigns `default_ttl` to any `put` without an explicit TTL. Supports **FIFO / Time-Window Compaction** to drop entire expired SSTables in `O(1)` without rewriting keys.                        | Sessions, rate-limit counters, ephemeral caches, job queues. |

- **TTL Clock Semantics:** The engine stores expiration timestamps (`expires_at_ms`) as wall-clock Unix epoch milliseconds. TTLs then remain deterministic across process restarts and checkpoint restores. Expired keys become invisible to reads immediately once `now_ms >= expires_at_ms`, independent of background compaction timing.

### 3.3 Storage Residency Modes (`StorageMode`)

Every scope declares where its data lives. The manifest stores the mode (`CreateScope` tag value), so it survives recovery.

| Mode                              | WAL             | MemTable and SSTable | Crash Behavior                                                            |
| :-------------------------------- | :-------------- | :------------------- | :------------------------------------------------------------------------ |
| `StorageMode::Disk`               | Written to disk | Written to disk      | Full durability and recovery through the WAL and SSTables.                |
| `StorageMode::InMemory`           | Skipped         | Kept only in RAM     | No data survives a process restart. Use it for pure caches.               |
| `StorageMode::InMemoryPersistent` | Written to disk | Kept only in RAM     | The WAL replays into RAM on open. `Db::flush` writes a recovery snapshot. |

- **Recovery Snapshots:** `Db::flush()` writes `<db_root>/snapshots/<scope_id>.snapshot` with magic `STORKSNAP` and version `1`. The snapshot records `snapshot_seq`; recovery skips WAL operations at or below that sequence.
- **Shutdown Flush:** `Drop for Db` flushes every scope when the last handle drops. This keeps in-memory scopes recoverable across a clean restart.
- **Process-Only Mode:** `Db::open_in_memory(options)` opens a database that uses no disk at all. The engine creates no file lock, WAL, or manifest.

### 3.4 Client-Side Read Cache

The SDK offers an optional, per-scope read cache. It is disabled by default.

- **Configuration:** `CacheOptions { enabled: false, max_entries_per_scope: 1024 }`. Enable it with `CacheOptions::default().enable()` and pass it to `StorkvPoolOptions::cache`.
- **Invalidation:** Each cached scope holds a watch subscription. A `Put` or `Delete` event updates or removes the matching entry. A `DropScope` or `InvalidateScope` event clears the scope. Reads store the key's absolute `expires_at_ms` from the server, so a cached entry becomes a miss when that expiry passes.
- **Disconnect Handling:** A `WatchCursorExpired` reply clears the cache once and resubscribes from the beginning of the retained history. Any other transport disconnect resubscribes from the next expected sequence without clearing valid entries.
- **Bounded Memory:** Each scope keeps at most `max_entries_per_scope` entries in a least-recently-used map. Writes that the pool performs update the cache directly.

---

## 4. Failure & Backup Model

### 4.1 Crash & Torn-Write Recovery

1. **Single-Process Lock:** `Db::open()` acquires an exclusive `flock()` on `<db_root>/LOCK`. Opening an already-locked directory fails immediately with `StorkvError::DatabaseLocked`.
2. **Atomic `MANIFEST` Activation:**
   - The engine appends all structural state transitions (flushed SSTables, compacted SSTables, created/dropped scopes, pinned snapshots) as `CRC32C`-framed `VersionEdit` records to `MANIFEST-<num>`.
   - To roll a new manifest, the engine writes `CURRENT.tmp`, calls `fdatasync()`, executes atomic POSIX `rename("CURRENT.tmp", "CURRENT")`, and calls `fsync()` on `<db_root>`.
3. **Torn WAL Tail Handling:**
   - Startup recovery replays WAL segments sequentially from `min_unflushed_wal_number`.
   - The engine verifies each frame's `CRC32C` before it applies the operations.
   - The final frame in the last WAL segment can fail `CRC32C` verification or have a truncated tail. In that case, the engine truncates the file back to the end of the last valid frame. A mid-write `SIGKILL` or power loss can cause the truncation. The engine logs a structured `RecoveryWarning::TornWalTailTruncated` metric and completes startup cleanly.
   - A corrupted frame in the _middle_ of a WAL segment indicates storage media bit-rot. In that case, startup halts with `StorkvError::Corruption` unless `RecoveryMode::SkipCorruptedFrames` is explicitly enabled.

### 4.2 Hot Checkpoints & <= 5-Minute RPO Backup Model

StorKV guarantees a **Recovery Point Objective (RPO) <= 5 minutes** without halting reads or writes:

1. **WAL Segment Rotation:** The active `.wal` file rotates automatically when it reaches `max_wal_segment_bytes` (`32 MiB`) or when `wal_seal_interval` (`300s` / 5 minutes) elapses since segment creation. Sealed WAL segments (`0000000000000001.wal`) are immutable and immediately eligible for incremental shipping to off-box object storage or backup targets.
2. **Zero-Copy MVCC Checkpoints (`db.checkpoint(dest_dir)`):**
   - Acquires a temporary snapshot pin at `last_visible_seq` so compaction cannot delete live SSTables.
   - Flushes active `MemTable`s or records the exact active WAL offset.
   - Creates hard links (`std::fs::hard_link`) for every live `.sst` file into `dest_dir/scopes/<id>/` in `O(1)` time with zero block copying.
   - Copies `CURRENT`, the active `MANIFEST`, and unmerged WAL segments into `dest_dir/`, calls `fsync()` on all copied files and directories, and releases the snapshot pin.

### 4.3 Autonomous Backup & Point-in-Time Recovery

1. **Scheduler:** `Db::start_auto_backup(BackupConfig)` runs a dedicated std thread. The thread triggers full checkpoint generations on `full_backup_interval`, optionally ships each newly sealed WAL segment, and prunes expired generations. `Db::stop_auto_backup()` stops it without affecting foreground reads or writes.
2. **Sinks:** `LocalFilesystemSink` writes atomic `full-<timestamp_ms>-<seq>/` generation directories plus `wal/<segment>.wal` files and a checksummed `BACKUP_MANIFEST.json` (sequence range, creation time, file list, sizes, CRC32C digests). `CommandPipeSink` streams optionally compressed (`none`, `zstd`, `lz4`) archives to an external command's stdin so tools such as `rclone` or `aws s3 cp -` handle object storage.
3. **Retention:** The scheduler keeps the newest `max_full_backups` generations and removes WAL segments older than `max_wal_age`. Pipe sinks report remote-managed pruning and leave object lifecycle to the operator.
4. **Restore:** `Db::restore_from_backup(backup_root, target_dir, target_seq)` verifies every reachable manifest and artifact checksum. It selects the newest full generation with `checkpoint_seq <= target_seq`, or the newest generation when no target is given. It then replays archived WAL segments up to the target sequence. Finally, it refuses to write into a non-empty destination.
5. **Verification:** `Db::verify_backup(target_seq)` reports generations, files, bytes, WAL segments, and structured errors without mutating the backup tree. Corrupt or incomplete generations are never selected for restore.
6. **Wire and tooling:** `TriggerBackup`, `BackupStatus`, and `VerifyBackup` are append-only protocol extensions. `storkvd` exposes backup flags, `storkvctl` exposes `backup`, `backup-status`, `backup-verify`, and `restore`, and `storkv-top` renders live backup state.

### 4.4 Multi-Transport and Compatibility Front Ends

All transports execute through the same `Server::dispatch_request` core, so admin policy, telemetry, OCC conflict detection, and Watch events are identical regardless of protocol. HTTP, WebSocket, and gRPC are additive listeners; the native `STORKPRT` v1 frame format stays unchanged. Redis, Memcached, and etcd adapters map onto ordinary scopes (`default` / `redis_db_<n>`, `memcached`, and `etcd`) with no separate storage format or recovery path. The embedded `Tree` adapter is a thin wrapper over `Db` scopes.

The read consistency level is per connection. Each connection starts from the server default. A `ConfigureConsistency` request changes only the connection that sent it, so one client cannot change the read policy of another client. On a replica, the default is `Eventual`.

A native connection presents the shared admin token with `AuthenticateAdmin { token }` (request opcode `32`). The server compares the token with its configured admin token. A valid token returns `Empty`. An invalid token or a server without an admin token returns `Unauthorized`.

The Redis adapter bounds untrusted input. An inline command line accepts at most 64 KiB. A request buffer accepts at most about 256 MiB. A `MATCH` or `KEYS` pattern accepts at most 1,024 bytes. The glob matcher is iterative with an `O(pattern_len * text_len)` worst case. A Redis or Memcached flush writes one range tombstone rather than reading each key. When `--strict-admin` is active, the server denies `FLUSHDB`, `FLUSHALL`, and Memcached `flush_all`.

### 4.5 Primary and Replica WAL Streaming

StorKV supports asynchronous, single-primary replication with explicit consistency levels:

1. **Roles:** `--role <standalone|primary|replica>` selects the node role. A standalone node serves local reads and writes. A primary serves reads and writes, and streams committed WAL frames. A replica applies frames from one primary and rejects writes.
2. **Stream:** A replica connects to `--primary-uri` with the native transport and opens `ReplicationStart { from_seq }` (request opcode `27`). The primary replays retained frames with `batch_seq >= from_seq` and then streams live frames as `ReplicationFrame { sent_at_ms, frame }` (response opcode `15`). The frame bytes use the standard `WalBatchFrame` encoding. The replica appends them to its own WAL and applies the operations in sequence order. Each stream has a queue of 1024 frames, and the primary accepts at most 1024 stream subscribers. The primary removes a slow subscriber when its queue fills. A replay accepts at most 1024 frames and 16 MiB. When `--strict-admin` is active, only an admin connection can open the stream.
3. **Snapshot Catch-Up:** When the replica cursor is older than the retained WAL, the primary first acknowledges the stream with `Empty`. It then sends `ReplicationSnapshot { snapshot_seq, scopes, entries: Vec<(scope_id, key, value, expires_at_ms)> }` (response opcode `16`). The snapshot lists every live scope (including empty ones) and every visible key with its absolute expiry. The replica removes local keys and scopes absent from the snapshot. It then writes the snapshot entries at `snapshot_seq` and resumes from that sequence.
4. **Consistency Levels:** A client selects a level with `ConfigureConsistency { consistency }` (request opcode `28`). `Consistency::Strong` requires the primary, so a replica rejects data reads and writes with `NotPrimary`. `Consistency::BoundedStaleness { max_lag_ms }` lets a replica serve reads while its lag stays at or below the bound, and returns `StaleReplica { lag_ms, max_lag_ms }` otherwise. `Consistency::Eventual` lets a replica serve reads at any lag. Lag is `now - last_frame_sent_at_ms`.
5. **Failure Model:** Replication is asynchronous and has no quorum or leader election. The PACELC model prefers availability and low latency during a partition, at the cost of temporary staleness. A replica reconnects with backoff and resumes from its last applied sequence.

---

## 5. Out of Scope (v1 Non-Goals)

To keep the core storage engine rock-solid, fast, and maintainable, the following are explicitly excluded from v1:

1. **No SQL Query Parser or Relational Planner:** Access is strictly programmatic via key-value, prefix-scan, range-scan, `Merge`, and `Watch` APIs.
2. **No Secondary Indexes:** Applications requiring secondary lookups maintain index keys inside a dedicated scope within the same atomic `Transaction`.
3. **No Multi-Node Distributed Consensus (Raft):** v1 focuses on single-node vertical performance and crash-proof local I/O. It adds asynchronous primary-to-replica WAL streaming with explicit consistency levels (see 4.5). It still has no quorum commit, leader election, or automatic failover. The project defers distributed consensus to v2.
4. **No Multi-Process Shared-Memory Access:** Multiple processes must communicate with `storkvd` over TCP or Unix Domain Sockets. They must not open the same data directory directly.
5. **No Dynamic User-Loaded Native `.so`/Wasm Plugins in `storkv-core`:** The engine registers custom merge operators in v1 statically via Rust traits (`MergeOperator`). This preserves zero-overhead inlining and type safety.
