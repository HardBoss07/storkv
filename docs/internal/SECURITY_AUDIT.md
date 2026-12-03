<p align="left">
  <img alt="StorKV" src="../../assets/logo.svg" width="44" height="44" />
</p>

# StorKV Security Audit

## 1. Audit Metadata

| Field             | Value                                                                 |
| :---------------- | :-------------------------------------------------------------------- |
| Project           | StorKV (`storkv`)                                                     |
| Audit date        | 2026-12-02 (follow-up; prior remediation verified 2026-11-30)         |
| Branch            | `main`                                                                |
| HEAD commit       | `2c6014cc199064d32c196d41cf6f62a0db7eb873` (`2026-12-02`)             |
| Audit baseline    | `c1f240f2922a3b8e75944a10fc7c5b57c1ed666e` (`2026-11-28`)             |
| Previous baseline | `cc14dec8221f9b9e21cda9146015a4c5391859ef` (`2026-11-20`, superseded) |
| Method            | Source review, supply-chain tools, and crate-scoped test execution     |
| Constraints       | Uncommitted working tree. No live network probe.                      |
| Sole output       | `docs/internal/SECURITY_AUDIT.md` plus uncommitted hardening fixes    |

This audit uses the Cloudflare `security-audit` bar. A finding requires a real trust boundary, a verified code path, a missing control, and a bounded impact. Defense-in-depth improvements and API parity gaps without a direct security boundary violation are recorded as hardening notes.

The previous audit report (`cc14dec8221f9b9e21cda9146015a4c5391859ef`, `2026-11-20`) was outdated relative to `HEAD` (`c1f240f2922a3b8e75944a10fc7c5b57c1ed666e`, `2026-11-28`). This document supersedes the `2026-11-20` report, records controls already completed and verified at `c1f240f` (Section 6), lists all confirmed findings (`F-01` through `F-11`, Section 3), tracks carry-over items to verify against the live tree (`N-01` through `N-06`, Section 4), and tracks hardening and API parity items (`H-01` through `H-10`, Section 5) as an actionable checklist.

### 1.0 Follow-up audit (2026-12-02)

This pass re-checked the workspace at `2c6014cc` (`2026-12-02`) and added two supply-chain tools and two configuration hardening fixes.

**Supply chain**

| Check                          | Result                                                                                                 |
| :----------------------------- | :----------------------------------------------------------------------------------------------------- |
| `cargo audit --deny warnings`  | Exit 0.                                                                                                |
| `cargo deny check`             | Exit 0 (`advisories ok, bans ok, licenses ok, sources ok`).                                            |
| Locked TLS and HTTP stack      | `rustls` and `ring` (no `aws-lc-rs`), `tokio`, `hyper`, `tonic`, and `h2` present at locked versions.  |
| `cargo build --release --locked --workspace` | Exit 0.                                                                                    |

The first `cargo audit` run failed on `RUSTSEC-2023-0089` (`atomic-polyfill` unmaintained) and `RUSTSEC-2026-0574` through `RUSTSEC-2026-0582` (`heapless 0.7.17` unsound). The fix disables the `postcard` default features and keeps only `alloc`. The dependency tree no longer contains `heapless 0.7.17` or `atomic-polyfill 1.0.3`.

The first `cargo deny check` run failed the license policy because the workspace used the deprecated SPDX identifier `AGPL-3.0`. The workspace now declares `AGPL-3.0-only`, which matches `deny.toml`. `cargo deny` still prints warnings for duplicate crate versions and for license allowances that the tree does not encounter. The policy sets `multiple-versions = "warn"`, so these warnings do not fail the check. They are tracked as `B-01` in the backlog.

**Audited scope**

- `crates/**` and `xtask/**`: authentication and admin parity on every listener, protocol frame and parser bounds, WAL and SSTable corruption handling, compaction result application, backup and restore path safety, secret exposure, and FFI ownership and alignment contracts.
- `bindings/**`: C ABI null, length, alignment, UTF-8, and free contracts.
- `presets/**`, `showcase/**`, `deny.toml`, `Cargo.lock`, and the operations and reference documentation.

**Findings fixed in this pass**

| ID     | Severity | Finding                                                                                                                                                                                                                         | Fix                                                                                                  |
| :----- | :------- | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | :--------------------------------------------------------------------------------------------------- |
| `F-12` | MEDIUM   | An empty inline admin token (`--admin-token ""` or `STORKV_ADMIN_TOKEN=""`) became `Some("")`. `tokens_match("", "")` then accepted an empty header, and the Redis fallback made an empty `AUTH` password succeed.                  | `resolve_admin_token` rejects a whitespace-only inline token. `storkvd` treats an empty Redis password as unset. Regression tests: `empty_inline_admin_token_fails_fast` and `empty_admin_token_file_fails_fast`. |
| `F-13` | LOW      | Documentation drift: the dashboard table omitted `storkv-top --admin-token`, the `storkvctl` reference denied every environment variable, and the native admin section omitted the `AuthenticateAdmin` handshake.                 | Updated `docs/operations/configuration.md`, `docs/operations/tls-and-authentication.md`, and `docs/reference/cli-storkvctl.md`. |

No open Critical, High, or Medium finding remains after these fixes. The controls from `F-01` through `F-11` are re-verified in the live tree, including the `apply_to_levels` retain-by-file-number fix for `F-01` and the constant-time admin token compare.

### 1.0.1 Deferred Low and Informational backlog (`v0.1.1`)

| ID     | Severity | Item                                                                                                                                                              | Reason for deferral                                                                 |
| :----- | :------- | :---------------------------------------------------------------------------------------------------------------------------------------------------------------- | :---------------------------------------------------------------------------------- |
| `B-01` | INFO     | Duplicate crate versions and unused license allowances reported by `cargo deny`.                                                                                   | Policy is `warn` and exit code is 0. No security impact.                            |
| `B-02` | LOW      | `Args` and `FileConfig` derive `Debug` and hold token and password fields.                                                                                         | Neither value is logged today. Remove or redact the derive in `v0.1.1`.              |
| `B-03` | INFO     | FFI `acquire` trusts any aligned caller pointer before it dereferences the handle cell.                                                                            | The C ABI contract requires a pointer from the matching `allocate`. A live-handle registry is a larger change. |
| `B-04` | INFO     | `storkv_tx_run` disposes the callback transaction handle when the callback returns.                                                                                | The documented contract is synchronous callback use. An asynchronous use is caller error. |
| `B-05` | INFO     | A failed Redis `HELLO ... AUTH` leaves an already-authenticated session authenticated.                                                                             | This matches Redis re-authentication behavior and does not grant new access.         |
| `B-06` | INFO     | `CreateScope` is a data-plane write, not an admin-only request under `strict_admin`.                                                                                | Scope creation is a documented data-plane operation. `DropScope` remains admin-only. |

### 1.1 Severity Counts

| Severity            | Open (`[ ]`) | Resolved (`[x]`) |
| :------------------ | -----------: | ---------------: |
| `CRITICAL`          |            0 |                1 |
| `HIGH`              |            0 |                3 |
| `MEDIUM`            |            0 |                5 |
| `LOW`               |            0 |                4 |
| **Total confirmed** |        **0** |           **13** |

The counts include `F-12` and `F-13` from the `2026-12-02` follow-up pass.

| Other class                 | Open (`[ ]`) | Closed / Verified (`[x]`) |
| :-------------------------- | -----------: | ------------------------: |
| `NEEDS_VALIDATION`          |            0 |                         6 |
| `HARDENING_NOTE`            |            0 |                        10 |
| `CLOSED_FROM_PREVIOUS`      |            0 |                         5 |
| `REJECTED` (from `cc14dec`) |            0 |                        15 |

### 1.2 Executive Summary

Between `cc14dec` (`2026-11-20`) and `c1f240f` (`2026-11-28`), several controls from the prior audit were implemented:

- Local SDK cache entries written via `Scope::get` and `Scope::put_with_ttl` now track server-side `expires_at_ms` deadlines (`C-01`).
- Native protocol TLS (`crates/storkv-server/src/tls.rs`) is implemented using Rustls PEM certificate and private-key loading (`C-02`).
- Redis `AUTH` with constant-time password verification (`subtle::ConstantTimeEq`) is implemented (`C-03`).
- Workspace-wide static scans confirm zero `.unwrap()`, `.expect()`, `panic!()`, `todo!()`, `unimplemented!()`, or `TODO`/`FIXME` markers in production crate sources (`C-04`, `C-05`).

Review of `c1f240f` (`2026-11-28`) identifies eleven open issues across the storage engine, C ABI FFI boundary, backup/restore pipelines, compatibility protocols, and HTTP REST transport:

1. **Silent durable data loss in leveled compaction (`F-01`, `CRITICAL`)**: `apply_compaction_result` clears the entire `LEVEL_ZERO` vector after releasing the lock during SSTable I/O, wiping out any L0 SSTables flushed concurrently while compaction runs.
2. **FFI undefined behavior and cross-thread use-after-free (`F-02`, `F-03`, `HIGH`)**: `tx_from_raw` hands out unsynchronized `&mut *handle.transaction` references via `#[allow(clippy::mut_from_ref)]`, raw pointer reads/writes and `StorkvSlice` conversions omit alignment and `isize::MAX` checks, and `storkv_watch_close` / `storkv_pool_close` / `storkv_scope_close` can free handles concurrently while another thread executes a blocking runtime call.
3. **Backup pipe symlink traversal (`F-04`, `HIGH`) and restore TOCTOU (`F-05`, `MEDIUM`)**: `sink_pipe::archive::collect_entries` follows symlinks via `path.is_dir()` instead of `symlink_metadata`, while `restore::staging::prepare_target` uses `exists()` + `remove_dir_all()` across a TOCTOU window.
4. **Compaction MVCC snapshot violation and overlapping L1 ranges (`F-06`, `MEDIUM`)**: `write_compacted_sstable` drops expired keys without checking `seq < gc_safe_seq`, and `select_source_files` never merges overlapping `LEVEL_ONE` SSTables.
5. **HTTP REST silent data corruption and unbounded scan fallback (`F-07`, `F-08`, `MEDIUM`)**: REST `merge` converts malformed JSON or unknown `"op"` strings into `+1` counter increments, and REST `scan` silently turns invalid base64 bounds into unbounded full-scope scans.
6. **Compaction cleanup stall stranding (`F-09`, `LOW`), etcd expired lease resurrection (`F-10`, `LOW`), and Redis re-`AUTH` state retention (`F-11`, `LOW`)**.

## 2. Architecture and Trust-Boundary Map

### 2.1 Untrusted Entrypoints

| Entrypoint                            | Code                                                                                                                                                  | Privilege gate                                                                                          |
| :------------------------------------ | :---------------------------------------------------------------------------------------------------------------------------------------------------- | :------------------------------------------------------------------------------------------------------ |
| Native TCP, TLS, and UDS (`STORKPRT`) | `crates/storkv-server/src/server/listener.rs:20-60,68-101,108-158`; `crates/storkv-server/src/tls.rs:23-44`; `crates/storkv-proto/src/frame.rs:11-12` | `is_admin` comes from the listener. Native TLS uses Rustls PEM certificates (`with_no_client_auth`).    |
| HTTP REST and JSON-RPC                | `crates/storkv-server/src/transports/http.rs:31-50`; `crates/storkv-server/src/transports/http/rest_data/key.rs:17-193`; `rest_data/scan.rs:14-105`   | `HttpState::is_admin` checks `x-storkv-admin-token` or bearer token. Data routes call `state.dispatch`. |
| WebSocket binary and JSON-RPC         | `crates/storkv-server/src/transports/ws/session/routing.rs:25-44`; `crates/storkv-server/src/transports/ws/session.rs:141,183`                        | Token check at upgrade. Requests call `dispatch_request`.                                               |
| gRPC data and admin                   | `crates/storkv-server/src/transports/grpc.rs:72-96`; `crates/storkv-server/src/transports/grpc/service/data.rs:16-169`                                | Metadata token check. Data methods call `dispatch`.                                                     |
| Redis RESP2/RESP3                     | `crates/storkv-server/src/compat/redis.rs:30-70`; `crates/storkv-server/src/compat/redis/commands_client.rs:17-46`                                    | Optional password `AUTH` (`ConstantTimeEq`). Replica write gate tracked under `N-01`.                   |
| Memcached ASCII                       | `crates/storkv-server/src/compat/memcached.rs:20-60`                                                                                                  | No authentication. Replica write gate tracked under `N-01`.                                             |
| etcd v3 JSON                          | `crates/storkv-server/src/compat/etcd_http.rs:18-135`; `crates/storkv-server/src/compat/etcd_http/lease_registry.rs:24-121`                           | No authentication. In-memory lease table (`LeaseRegistry`). Replica write gate tracked under `N-01`.    |
| C ABI (`storkv-ffi`)                  | `crates/storkv-ffi/src/pool.rs`, `watch.rs`, `transaction.rs`, `handles.rs`, `scope/put_if.rs`, `types.rs`                                            | Caller-owned raw pointers and opaque handles across C, C++, Python, Java, and TypeScript bindings.      |
| Backup pipe & restore pipelines       | `crates/storkv-core/src/backup/sink_pipe/process.rs`, `archive.rs`, `restore/staging.rs`, `manifest/paths.rs`                                         | Operator-configured command pipe and backup/restore directories.                                        |
| Storage compaction & backpressure     | `crates/storkv-core/src/compaction/leveled.rs`, `db_ops/compaction_apply.rs`, `db_ops/backpressure.rs`                                                | Background and foreground flush/compaction and write-stall watermarks.                                  |

### 2.2 Principals and Boundaries

| Principal                      | Resource                          | Control                                                                                                                             |
| :----------------------------- | :-------------------------------- | :---------------------------------------------------------------------------------------------------------------------------------- |
| Non-admin network client       | Admin-only request set            | `dispatch_request` at `crates/storkv-server/src/dispatch.rs:26-28`; set at `crates/storkv-proto/src/request/types/methods.rs:10-23` |
| Admin listener or token holder | Global state and backup internals | `strict_admin` and `TransportOptions::grants_admin` at `crates/storkv-server/src/transports.rs:61-83`                               |
| Local user                     | Native admin Unix socket          | Parent `0700` and socket `0600` at `crates/storkv-server/src/bin/storkvd.rs:161-172`                                                |
| Any client                     | Scope data                        | Logical namespace (`SPEC.md:23`), not a security tenant                                                                             |
| Redis client                   | Redis session state               | `AUTH` verified via `subtle::ConstantTimeEq` (`commands_client.rs:34-45, 99-101`)                                                   |
| Backup / restore operator      | Backup root, target dir, pipe cmd | Path confinement (`manifest/paths.rs`), symlink checks (`staging.rs`), child process spawn (`process.rs`)                           |
| C / FFI caller                 | Opaque handles and slices         | Null checks and `catch_unwind` guards (`guard_status` / `guard_void`), missing alignment & cross-thread lifetime guards             |

### 2.3 Coverage Ledger

| Area                          | Files reviewed                                                                                                                      | Result                                                                  |
| :---------------------------- | :---------------------------------------------------------------------------------------------------------------------------------- | :---------------------------------------------------------------------- |
| Panic / marker hygiene        | Workspace-wide `rg` across `crates/`, `tests/`, `xtask/`                                                                            | Clean: 0 panics/unwraps in prod, 0 TODO/FIXME markers (`C-04`, `C-05`)  |
| Compaction & backpressure     | `crates/storkv-core/src/compaction/leveled.rs`, `db_ops/compaction_apply.rs`, `db_ops/backpressure.rs`                              | L0 wipeout (`F-01`), MVCC/L1 (`F-06`), cleanup (`F-09`), stall (`H-06`) |
| Backup pipe & restore         | `crates/storkv-core/src/backup/sink_pipe/process.rs`, `archive.rs`, `restore/staging.rs`, `manifest/paths.rs`                       | Symlink walk (`F-04`), TOCTOU delete (`F-05`), pipe/path (`H-01..03`)   |
| FFI C ABI                     | `crates/storkv-ffi/src/watch.rs`, `pool.rs`, `scope/put_if.rs`, `transaction.rs`, `handles.rs`, `types.rs`, `types/put_if.rs`       | Aliasing UB (`F-02`), close UAF (`F-03`), UTF-8/out-param (`H-05`)      |
| Native TLS                    | `crates/storkv-server/src/tls.rs`                                                                                                   | Server PEM loader closed (`C-02`); mTLS/multi-key note (`H-04`)         |
| Redis client commands         | `crates/storkv-server/src/compat/redis/commands_client.rs`                                                                          | `AUTH` added (`C-03`); re-auth & `SETNAME` defect (`F-11`)              |
| etcd lease registry           | `crates/storkv-server/src/compat/etcd_http/lease_registry.rs`                                                                       | Expired lease resurrection (`F-10`); `O(L*K)` scan (`H-08`)             |
| HTTP REST data handlers       | `crates/storkv-server/src/transports/http/rest_data/key.rs`, `scan.rs`                                                              | Merge corruption (`F-07`), scan fallback (`F-08`), parity (`H-09`)      |
| Client & SDK data/cache ops   | `crates/storkv-client/src/async_client/data_ops.rs`, `put_if.rs`; `crates/storkv-sdk/src/scope/cached.rs`, `ops.rs`                 | Local TTL cached (`C-01`); race & scan options (`N-04`, `H-09`)         |
| Carry-over replication/compat | `crates/storkv-server/src/compat/*`, `server/session.rs`, `core/db_ops/replication.rs`, `sdk/watch/invalidator.rs`, `client/uri.rs` | Tracked in Section 4 (`N-01` through `N-06`) and `H-10`                 |

## 3. Confirmed Findings

### - [x] F-01: Concurrent L0 flush wipeout during leveled compaction

| Field    | Value                                        |
| :------- | :------------------------------------------- |
| Verdict  | `CONFIRMED`                                  |
| Severity | `CRITICAL`                                   |
| Boundary | Storage engine durability and data integrity |
| Status   | Resolved                                     |

**Locations**

- `crates/storkv-core/src/compaction/leveled.rs:62-70`
- `crates/storkv-core/src/compaction/leveled.rs:166-172`

**Description**

`compact_leveled` selects compaction inputs by calling `select_source_files(scope)`, which acquires a read lock on `scope.sst_levels`, clones the current `LEVEL_ZERO` vector, and immediately releases the lock (`crates/storkv-core/src/compaction/leveled.rs:62-70`). Compaction then performs disk I/O in `read_source_entries` and `write_compacted_sstable` without holding `sst_levels`.

When I/O finishes, `apply_compaction_result` acquires the write lock on `scope.sst_levels` and unconditionally executes `files.clear()` on `LEVEL_ZERO` (`crates/storkv-core/src/compaction/leveled.rs:166-172`).

**Impact**

Any MemTable flush that completes and appends a new SSTable to `LEVEL_ZERO` while an L0-to-L1 compaction is in progress is silently removed from `scope.sst_levels` by `files.clear()`. Committed writes in those newly flushed L0 SSTables vanish from reads and future compactions, causing silent data loss.

**Preconditions**

- `LEVEL_ZERO` reaches `LEVEL_ZERO_TRIGGER` (4 files).
- A foreground or background MemTable flush completes and registers a new L0 file while `compact_leveled` is reading or writing SSTables.

**Recommendation**

Pass the compacted `&[SstFileMeta]` (or a `HashSet<u64>` of compacted `file_num`s) into `apply_compaction_result` and retain non-compacted L0 files via `files.retain(|meta| !compacted_file_nums.contains(&meta.file_num))`.

---

### - [x] F-02: FFI aliased `&mut` Undefined Behavior and unvalidated raw pointer alignment/slices

| Field    | Value                   |
| :------- | :---------------------- |
| Verdict  | `CONFIRMED`             |
| Severity | `HIGH`                  |
| Boundary | C ABI FFI memory safety |
| Status   | Resolved                |

**Locations**

- `crates/storkv-ffi/src/transaction.rs:83-89`
- `crates/storkv-ffi/src/handles.rs:41-53`
- `crates/storkv-ffi/src/scope/put_if.rs:40, 50, 68`
- `crates/storkv-ffi/src/types/put_if.rs:58`
- `crates/storkv-ffi/src/types.rs:96`
- `crates/storkv-ffi/src/watch.rs:18-25, 53, 66, 101, 127`
- `crates/storkv-ffi/src/pool.rs:39, 46, 59, 104, 126, 138`

**Description**

`tx_from_raw` suppresses `clippy::mut_from_ref` and casts an immutable pointer field inside `&TxHandle` directly into `&mut *handle.transaction` (`crates/storkv-ffi/src/transaction.rs:83-89`). If two threads invoke any `storkv_tx_*` function concurrently with the same `StorkvTxHandle`, Rust creates two simultaneous `&mut` references to the same transaction struct, which is immediate Undefined Behavior.

Additionally, raw pointer casts and dereferences across `handles.rs:41-53` (`pointer.cast::<T>().as_ref()`), `scope/put_if.rs:40, 50, 68`, `watch.rs:53, 66, 101, 127`, and `pool.rs:39, 46, 59, 104, 126, 138` check only `is_null()` and never verify `pointer.is_aligned()`. Similarly, `StorkvSlice::as_bytes` (`types.rs:96`), `StorkvPutCondition::to_core` (`types/put_if.rs:58`), and duplicated `slice_bytes` helpers (`watch.rs:18-25`, `transaction.rs:32-39`, `scope/read.rs:10-17`) call `std::slice::from_raw_parts` without checking `data.is_aligned()` or `len <= isize::MAX as usize`.

**Impact**

Misaligned C/FFI caller pointers, oversized slice lengths, or concurrent FFI calls on a transaction handle trigger immediate Rust Undefined Behavior (memory corruption or process abort).

**Preconditions**

- A C, C++, Python, Java, or TypeScript caller passes an unaligned pointer, an invalid `StorkvSlice` in `StorkvPutCondition::expected_value`, or uses one `StorkvTxHandle` from two threads.

**Recommendation**

Eliminate `#[allow(clippy::mut_from_ref)]` in `transaction.rs` by protecting `TxHandle` with synchronization or an atomic in-use state. Centralize slice validation in `StorkvSlice::try_as_bytes` checking alignment and `isize::MAX`, and verify `is_aligned()` before every raw pointer dereference and `.as_ref()` conversion.

---

### - [x] F-03: Cross-thread FFI handle close race causes use-after-free

| Field    | Value                              |
| :------- | :--------------------------------- |
| Verdict  | `CONFIRMED`                        |
| Severity | `HIGH`                             |
| Boundary | C ABI FFI concurrency and lifetime |
| Status   | Resolved                           |

**Locations**

- `crates/storkv-ffi/src/watch.rs:105-120, 153-155`
- `crates/storkv-ffi/src/pool.rs:72-78, 146-148`
- `crates/storkv-ffi/src/handles.rs:74-96`

**Description**

`storkv_watch_next` obtains a shared reference `&WatchHandle` via `watch_from_raw(watch)` and blocks on `exec(&handle.runtime, timed)` (`crates/storkv-ffi/src/watch.rs:105-120`). If another thread calls `storkv_watch_close(watch)` while `storkv_watch_next` is blocked waiting for an event, `drop_watch` immediately executes `Box::from_raw(pointer.cast::<WatchHandle>())` and drops the handle (`crates/storkv-ffi/src/handles.rs:95-97`). The same unsynchronized `Box::from_raw` reclamation exists in `storkv_pool_close` (`pool.rs:72-78`) and `storkv_scope_close` (`pool.rs:146-148`).

**Impact**

Closing a watch, scope, or pool handle from a shutdown/cancellation thread while an operation is in flight on another thread frees memory still borrowed by `exec(...)`, resulting in use-after-free.

**Preconditions**

- Multi-threaded FFI consumer invokes `storkv_watch_close` (or `storkv_pool_close` / `storkv_scope_close`) concurrently with an active call on that handle.

**Recommendation**

Manage internal FFI handle state behind `Arc` / atomic lifecycle state (or an active-borrow counter) so `*_close` marks the handle closed, wakes/cancels any blocked watcher, and defers deallocation until the last in-flight FFI call exits.

---

### - [x] F-04: Symlink traversal in command-pipe backup archive collection

| Field    | Value                                    |
| :------- | :--------------------------------------- |
| Verdict  | `CONFIRMED`                              |
| Severity | `HIGH`                                   |
| Boundary | Backup archive confinement (`sink_pipe`) |
| Status   | Resolved                                 |

**Locations**

- `crates/storkv-core/src/backup/sink_pipe/archive.rs:60-76`

**Description**

`collect_entries` traverses a backup directory recursively using `if path.is_dir()` (`crates/storkv-core/src/backup/sink_pipe/archive.rs:61`) and reads files with `std::fs::read(&path)?` (`line 76`). Unlike `restore/staging.rs:63-78`, which inspects `std::fs::symlink_metadata(&path)` and rejects symbolic links, `Path::is_dir()` follows symbolic links.

**Impact**

If a symbolic link exists inside the backup root (placed locally or via an untrusted staging tree), `collect_entries` follows it outside `root` and streams arbitrary host files into the backup archive pipe.

**Preconditions**

- Command-pipe backup is invoked on a directory tree containing a symlinked file or directory.

**Recommendation**

Use `std::fs::symlink_metadata(&path)?` in `collect_entries` and reject symlinks and non-regular files with `StorkvError::BackupCorruption`, matching `restore/staging.rs:63-78`.

---

### - [x] F-05: TOCTOU recursive deletion and symlink hazard in restore `prepare_target`

| Field    | Value                            |
| :------- | :------------------------------- |
| Verdict  | `CONFIRMED`                      |
| Severity | `MEDIUM`                         |
| Boundary | Restore target filesystem safety |
| Status   | Resolved                         |

**Locations**

- `crates/storkv-core/src/backup/restore/staging.rs:33-42`

**Description**

`prepare_target` checks `if !target.exists()` (which follows symlinks), opens `std::fs::read_dir(target)?` to verify the directory is empty, and then calls `std::fs::remove_dir_all(target)?` (`crates/storkv-core/src/backup/restore/staging.rs:33-42`).

**Impact**

Between `read_dir` and `remove_dir_all`, a concurrent process or symlink swap at `target` turns `remove_dir_all` into an unguarded recursive delete of whatever directory is now at `target`. Using `std::fs::remove_dir(target)` lets the OS kernel atomically enforce that `target` is an empty real directory.

**Preconditions**

- Restore runs against an existing empty target path while another process can modify or replace `target`.

**Recommendation**

Inspect `std::fs::symlink_metadata(target)` (returning `Ok(())` on `ErrorKind::NotFound`, rejecting symlinks/non-directories) and remove empty directories atomically with `std::fs::remove_dir(target)`.

---

### - [x] F-06: Leveled compaction drops MVCC-visible TTL entries and leaves overlapping L1 ranges

| Field    | Value                                      |
| :------- | :----------------------------------------- |
| Verdict  | `CONFIRMED`                                |
| Severity | `MEDIUM`                                   |
| Boundary | MVCC snapshot isolation and LSM compaction |
| Status   | Resolved                                   |

**Locations**

- `crates/storkv-core/src/compaction/leveled.rs:21-60`
- `crates/storkv-core/src/compaction/leveled.rs:116-138`

**Description**

In `write_compacted_sstable`, expired entries are dropped immediately at line `116` (`if is_expired(&internal_key, now_ms) { continue; }`) without checking `internal_key.seq < gc_safe_seq.get()`, unlike obsolete terminal versions at line `133` which check `internal_key.seq < gc_safe_seq.get()`. Furthermore, `select_source_files` (`lines 62-70`) selects only `LEVEL_ZERO` files and never selects overlapping `LEVEL_ONE` SSTables (nor compacts `L1 -> L2+`), causing `LEVEL_ONE` to accumulate overlapping key ranges indefinitely.

**Impact**

An active MVCC snapshot created before a key's TTL elapsed loses visibility of that key if compaction runs while the snapshot is open. Additionally, overlapping L1 SSTables degrade range-scan read amplification and prevent safe tombstone garbage collection across levels.

**Preconditions**

- A key with a TTL expires while an older MVCC snapshot is active, or multiple L0-to-L1 compactions run over overlapping key ranges.

**Recommendation**

Gate TTL entry dropping in `write_compacted_sstable` on `internal_key.seq < gc_safe_seq.get()`, and extend `select_source_files` / `compact_leveled` to include overlapping `LEVEL_ONE` files (and `L1 -> L2+` compaction when L1 exceeds target bytes).

---

### - [x] F-07: HTTP REST `merge` silently converts malformed JSON or unknown `op` into `+1` counter writes

| Field    | Value                                      |
| :------- | :----------------------------------------- |
| Verdict  | `CONFIRMED`                                |
| Severity | `MEDIUM`                                   |
| Boundary | HTTP REST API input validation & integrity |
| Status   | Resolved                                   |

**Locations**

- `crates/storkv-server/src/transports/http/rest_data/key.rs:99`
- `crates/storkv-server/src/transports/http/rest_data/key.rs:191`

**Description**

`merge` parses the HTTP body with `serde_json::from_slice::<Value>(&body).unwrap_or(Value::Null)` (`crates/storkv-server/src/transports/http/rest_data/key.rs:99`) and ends the `"op"` match with `_ => WireMergeOp::CounterAdd(parsed.get("delta").and_then(Value::as_i64).unwrap_or(1))` (`line 191`).

**Impact**

Any client sending malformed JSON, an empty body, or a misspelled `"op"` (such as `"bitOr"` or `"append_bytes"`) receives `200 OK` while silently mutating the target key as an integer `+1` counter increment.

**Preconditions**

- HTTP REST transport is enabled and a client sends `POST`/`PATCH` to the key merge endpoint with invalid JSON or an unrecognized `"op"` field.

**Recommendation**

Return `400 Bad Request` (`invalid_body`) when JSON parsing fails, when `"op"` is missing or unrecognized, or when `"delta"` in `"counter_add"` is not a valid `i64`.

---

### - [x] F-08: HTTP REST `scan` silently degrades invalid base64 bounds into full-scope scans

| Field    | Value                                         |
| :------- | :-------------------------------------------- |
| Verdict  | `CONFIRMED`                                   |
| Severity | `MEDIUM`                                      |
| Boundary | HTTP REST API input validation & availability |
| Status   | Resolved                                      |

**Locations**

- `crates/storkv-server/src/transports/http/rest_data/scan.rs:47-105`

**Description**

In `scan`, invalid base64 values in `prefix_b64` (`line 47`), `start_b64` (`line 71`), or `end_b64` (`line 83`) return `None` from `decode_base64` and fall through to `Request::Scan` with `start_key: None, end_key: None`.

**Impact**

A malformed `prefix_b64` or `start_b64` query parameter silently converts a targeted prefix/range query into an unbounded full-scope scan, returning unintended keys and causing excessive memory/CPU load on large scopes.

**Preconditions**

- A client queries the REST scan endpoint with malformed base64 in `prefix_b64`, `start_b64`, or `end_b64`.

**Recommendation**

Return `400 Bad Request` (`invalid_query`) immediately whenever `prefix_b64`, `start_b64`, or `end_b64` is present and fails `decode_base64`.

---

### - [x] F-09: Compaction cleanup aborts cache invalidation and write-stall wakeups on first file removal error

| Field    | Value                                           |
| :------- | :---------------------------------------------- |
| Verdict  | `CONFIRMED`                                     |
| Severity | `LOW`                                           |
| Boundary | Storage engine availability and cache coherence |
| Status   | Resolved                                        |

**Locations**

- `crates/storkv-core/src/db_ops/compaction_apply.rs:35-42`

**Description**

After `self.manifest_mgr.log_edit(edit)?` durably commits the compaction edit (`line 35`), the cleanup loop (`lines 36-40`) executes `scope.fs.remove_file(&path)?`. If removing the first obsolete SSTable fails (for example due to a transient Windows handle lock), `?` returns early before invalidating the block cache for remaining SSTables and before calling `self.notify_write_stall()` (`line 41`).

**Impact**

Stalled foreground writers remain parked until `STALL_RELIEF_INTERVAL` (2 seconds) even though L0 file count has already dropped below `l0_stop_writes_trigger`, and obsolete SST blocks remain cached.

**Preconditions**

- `scope.fs.remove_file` returns an error on any obsolete SSTable after manifest commit.

**Recommendation**

Invalidate `block_cache` for all obsolete SSTables and always call `self.notify_write_stall()` after `log_edit(edit)?` succeeds, recording file deletion failures for background retry instead of aborting early.

---

### - [x] F-10: etcd `LeaseRegistry` resurrects expired leases and allows stale `lease_for` ownership

| Field    | Value                              |
| :------- | :--------------------------------- |
| Verdict  | `CONFIRMED`                        |
| Severity | `LOW`                              |
| Boundary | etcd compatibility lease semantics |
| Status   | Resolved                           |

**Locations**

- `crates/storkv-server/src/compat/etcd_http/lease_registry.rs:61-69`
- `crates/storkv-server/src/compat/etcd_http/lease_registry.rs:98-102`

**Description**

`LeaseRegistry::lease_for` (`lines 61-69`) searches `inner.leases` without checking `lease.deadline_ms > now_ms`, returning expired lease IDs that have not yet been swept. `LeaseRegistry::refresh` (`lines 98-102`) updates `lease.deadline_ms = deadline_ms` unconditionally without verifying `lease.deadline_ms > now_ms`, allowing an expired lease to be resurrected if refreshed before `expiry`/`snapshot`/`status` removes it.

**Impact**

Clients can observe keys attached to expired leases or keep alive leases that already passed their TTL deadline.

**Preconditions**

- A lease passes `deadline_ms` and a `lease_for` or `refresh` call arrives before `expiry`, `snapshot`, `status`, or `take` removes the entry.

**Recommendation**

Check `lease.deadline_ms > now_ms` inside `lease_for` and `refresh` (removing expired entries and returning `0` / `false`), and return an error/false from `set_key_lease` when a non-zero target lease ID does not exist or is expired.

---

### - [x] F-11: Redis `AUTH` retains authenticated state on failed re-authentication and `CLIENT SETNAME ""` does not clear name

| Field    | Value                                 |
| :------- | :------------------------------------ |
| Verdict  | `CONFIRMED`                           |
| Severity | `LOW`                                 |
| Boundary | Redis protocol session authentication |
| Status   | Resolved                              |

**Locations**

- `crates/storkv-server/src/compat/redis/commands_client.rs:22-28`
- `crates/storkv-server/src/compat/redis/commands_client.rs:40-41`
- `crates/storkv-server/src/compat/redis/commands_client.rs:71`

**Description**

In `RedisSession::auth` (`lines 22-28`), a failed `verify_credentials` call returns `Err(response)` without setting `self.authenticated = false`, leaving a previously authenticated connection authorized even after an explicit failed re-`AUTH`. In `verify_credentials` (`line 41`), `username_ok && password_matches(configured, password)` short-circuits constant-time password comparison when the username does not match `default`. In `client_command` (`line 71`), `CLIENT SETNAME ""` sets `Some("")` instead of clearing `self.client_name = None` as specified by Redis.

**Impact**

Pooled connections that re-authenticate with invalid credentials retain prior privileges, and username validation leaks timing via early exit.

**Preconditions**

- Redis password authentication is configured and a client sends a second `AUTH` command with invalid credentials.

**Recommendation**

Set `self.authenticated = false` on failed `AUTH`, evaluate username and constant-time password verification without short-circuiting (`bool::from(password_matches(...)) & username_ok`), and clear `self.client_name = None` when `CLIENT SETNAME ""` is called.

## 4. Leads Requiring Verification

These six items originate from the `2026-11-20` baseline and must be checked against `HEAD` (`c1f240f2922a3b8e75944a10fc7c5b57c1ed666e`) and resolved if still present.

### - [x] N-01: Compatibility listeners bypass replica write rejection (`2026-11-20` F-01)

- **Locations**: `crates/storkv-server/src/compat/redis/commands_strings.rs`, `crates/storkv-server/src/compat/redis/commands_keys.rs`, `crates/storkv-server/src/compat/memcached/commands/store.rs`, `crates/storkv-server/src/compat/memcached/commands/modify.rs`, `crates/storkv-server/src/compat/etcd_http.rs`.
- **Action**: Verify whether a shared replica role guard rejects writes on `--role replica` with Redis `READONLY`, Memcached `SERVER_ERROR`, and etcd `NotPrimary`. Implement and add regression tests if missing.

### - [x] N-02: Replica recovery from an expired replication cursor (`2026-11-20` F-02)

- **Locations**: `crates/storkv-server/src/server/session.rs:141-204`, `crates/storkv-client/src/backend.rs:96-107`, `crates/storkv-server/src/replication.rs:37-50`.
- **Action**: Verify that `start_replication` and `Backend::start_replication` agree on `Response::Empty` vs `Response::ReplicationSnapshot` ordering so replicas recover cleanly when `from_seq` predates retained WAL history.

### - [x] N-03: Replication snapshot drops TTL and stale-key state (`2026-11-20` F-03)

- **Locations**: `crates/storkv-core/src/db_ops/replication.rs:86-131`.
- **Action**: Verify that `replication_snapshot` and `apply_replication_snapshot` preserve `expires_at_ms` and remove keys/scopes absent from the snapshot.

### - [x] N-04: SDK cache remote watch `PutWithTtl` propagation and two-round-trip `get` race (`2026-11-20` F-04 residual)

- **Locations**: `crates/storkv-sdk/src/scope/cached.rs:25-36`, `crates/storkv-sdk/src/cache/events.rs:28-43`.
- **Action**: Unify `Scope::get` + `key_meta` into an atomic single-round-trip read returning value + expiry, and ensure remote `PutWithTtl` watch events propagate `expires_at_ms` into the local SDK cache.

### - [x] N-05: Stalled watch streams can exhaust the blocking pool (`2026-11-20` N-01)

- **Locations**: `crates/storkv-server/src/server/session.rs:94-114`, `crates/storkv-server/src/transports/grpc/service/watch.rs:32-52`, `crates/storkv-server/src/transports/ws/session/watch.rs:48-67`.
- **Action**: Verify that watch forwarders use bounded async channels with `try_send` and evict slow consumers rather than parking `spawn_blocking` worker threads in `blocking_send`.

### - [x] N-06: Networked SDK cache watcher cannot recover from an expired cursor (`2026-11-20` N-02)

- **Locations**: `crates/storkv-sdk/src/watch/invalidator.rs:61-101`.
- **Action**: Handle `WatchCursorExpired` explicitly by resetting `next_seq` and clearing stale cache entries once rather than thrashing full cache clears every 250 ms.

## 5. Hardening Notes & API Parity Items

- [x] **H-01 (Command-pipe environment, timeout & `stderr` masking)**: In `crates/storkv-core/src/backup/sink_pipe/process.rs:11-48`, call `env_clear()` before spawning `sink.config.program`, enforce a configurable execution timeout, and inspect `output.status` / `output.stderr` before propagating `write_result?` so early child exit errors report `stderr`.
- [x] **H-02 (Command-pipe streaming & path length check)**: In `crates/storkv-core/src/backup/sink_pipe/archive.rs:26, 76`, use `u32::try_from(path_bytes.len())` and stream archive entries instead of buffering the entire backup tree in RAM.
- [x] **H-03 (Backup path control chars, Windows device names & `symlink_metadata`)**: In `crates/storkv-core/src/backup/manifest/paths.rs:23-42, 68-81`, reject NUL bytes, control characters, and Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`-`9`, `LPT1`-`9`); in `restore/staging.rs:84-94`, use `symlink_metadata` in `directory_size`.
- [x] **H-04 (Native TLS mTLS option & multi-key PEM rejection)**: In `crates/storkv-server/src/tls.rs:27-35, 68-85`, add `load_mtls_server_config` / `load_mtls_acceptor` with client CA verification, reject PEM files containing multiple private keys, and fix the `"token-safe"` doc typo (`"thread-safe"`).
- [x] **H-05 (FFI strict UTF-8 validation & out-param initialization)**: In `crates/storkv-ffi/src/pool.rs:11-20, 94-107`, validate strict UTF-8 via `CStr::to_str()` instead of `.to_string_lossy()` and initialize `*out_closed = 0` at entry in `storkv_pool_is_closed`.
- [x] **H-06 (Write backpressure single-flight flush & compaction relief)**: In `crates/storkv-core/src/db_ops/backpressure.rs:61-62, 116-131`, add a single-flight flush guard, flush scopes ordered by largest unflushed MemTable bytes first until below `max_total_wal_bytes`, and allow foreground compaction relief when `l0_blocked` persists even if `compaction_scheduler` is active.
- [x] **H-07 (Streaming k-way compaction merge)**: In `crates/storkv-core/src/compaction/leveled.rs:72-96`, replace full `BTreeMap<InternalKey, Bytes>` materialization in `read_source_entries` with a streaming k-way merge iterator over source `SstReader`s.
- [x] **H-08 (etcd `LeaseRegistry` $O(1)$ index & eviction)**: In `crates/storkv-server/src/compat/etcd_http/lease_registry.rs:38-40, 61-88`, add a reverse `HashMap<Bytes, u64>` key-to-lease index, add `evict_expired(now_ms)`, and wrap `next_id` safely past `0`.
- [x] **H-09 (HTTP REST, `AsyncClient`, and `Scope` parity)**:
  - `crates/storkv-server/src/transports/http/rest_data/key.rs:62-66`: return `400 Bad Request` on invalid/zero `ttl_ms` and expose `put_if`, `key_meta`, and `get_and_touch` endpoints.
  - `crates/storkv-server/src/transports/http/rest_data/scan.rs:22, 47-105`: return `400 Bad Request` on malformed JSON in `delete_range` and wire `limit`, `reverse`, and `keys_only` query parameters in `scan`.
  - `crates/storkv-client/src/async_client/data_ops.rs:133-182` and `crates/storkv-sdk/src/scope/ops.rs:14-35`: add `ScanOptions` (`limit`, `reverse`, `keys_only`) with `*_with_options` variants, plus `exists`, `key_meta`, and `get_and_touch` on `AsyncClient`.
  - `crates/storkv-sdk/src/scope/cached.rs:107-120`: update the local cache entry directly in `Scope::put_if` when `PutIfResult::Applied` succeeds.
- [x] **H-10 (Client-side `storkvs://` TLS & Redis `HELLO` role)**: Support `storkvs://` TLS in `storkv-client` (`uri.rs` / `transport.rs`) so replication and remote SDK clients can connect to TLS listeners, and ensure Redis `HELLO` (`commands_server.rs`) reports the configured role (`replica` vs `primary`).

## 6. Closed & Rejected Candidates

### Closed Since `cc14dec` (`2026-11-20`)

- [x] **C-01 (Closed in part from `2026-11-20` F-04 — Local SDK Cache TTL Storage)**: `Scope::get` (`crates/storkv-sdk/src/scope/cached.rs:25-36`) queries `connection.key_meta(self, key)` and calls `self.cache.store_with_expires_at_ms(key, value.clone(), meta.expires_at_ms)`, and `Scope::put_with_ttl` (`cached.rs:91-93`) calls `self.cache.store_with_ttl(key, Some(cached), ttl)`. Residual single-round-trip atomicity and watch `PutWithTtl` propagation are tracked under `N-04` and `H-09`.
- [x] **C-02 (Closed from `2026-11-20` H-01 server side — Native Listener TLS)**: `crates/storkv-server/src/tls.rs:23-85` implements Rustls PEM certificate and private-key loading with ALPN `b"storkv"`. Optional mTLS and client-side `storkvs://` TLS are tracked under `H-04` and `H-10`.
- [x] **C-03 (Closed from `2026-11-20` H-03 Redis side — Redis `AUTH`)**: `crates/storkv-server/src/compat/redis/commands_client.rs:17-46, 99-101` implements `AUTH` with constant-time password verification (`subtle::ConstantTimeEq`). Re-`AUTH` state reset is tracked under `F-11`.
- [x] **C-04 (Closed — Production Panic Macro Ban)**: `rg` across `crates/*/src/` confirms zero `.unwrap()`, `.expect()`, `panic!()`, `todo!()`, or `unimplemented!()` occurrences in non-test production code.
- [x] **C-05 (Closed — Code Markers Ban)**: `rg` across `crates/`, `tests/`, and `xtask/` confirms zero `TODO`, `FIXME`, `HACK`, `XXX`, `BUG`, or `#[ignore]` markers.

### Rejected Candidates (Verified in `cc14dec` Baseline)

- [x] **R-01**: Watch and replication queues are bounded (`crates/storkv-core/src/watch.rs:6-13`; `replication.rs:6-13`).
- [x] **R-02**: Repeated watch and replication requests stop prior tasks (`crates/storkv-server/src/server/session.rs:76, 140, 214-224`).
- [x] **R-03**: Redis inline commands enforce `MAX_INLINE_LINE_LEN` (`crates/storkv-server/src/compat/redis/codec_decode/parse.rs:8-12`).
- [x] **R-04**: Redis glob matching is iterative with `MAX_GLOB_PATTERN_LEN` (`crates/storkv-server/src/compat/redis/helpers/glob.rs:5-77`).
- [x] **R-05**: Consistency is scoped per connection (`crates/storkv-server/src/server/consistency.rs:5-37`).
- [x] **R-06**: SDK cache invalidates scope on `Merge` and `DeleteRange` (`crates/storkv-sdk/src/cache/events.rs:32-36`).
- [x] **R-07**: Native admin Unix socket sets `0700` parent and `0600` socket permissions (`crates/storkv-server/src/bin/storkvd.rs:161-172`).
- [x] **R-08**: Backup manifest paths reject `..`, `/` prefixes, and drive letters (`crates/storkv-core/src/backup/manifest/paths.rs:22-41`); symlink traversal in `sink_pipe` and control/device names are tracked separately as `F-04` and `H-03`.
- [x] **R-09**: WAL and SSTable decompression enforce `MAX_VAL_LEN` caps (`crates/storkv-core/src/wal/codec.rs:135-147`; `sstable/footer.rs:156-199`).
- [x] **R-10**: Frame decoding enforces `MAX_FRAME_SIZE` (64 MiB) (`crates/storkv-proto/src/frame.rs:11-12`).
- [x] **R-11**: Admin token comparison uses constant-time XOR accumulation (`crates/storkv-server/src/transports.rs:72-83`).
- [x] **R-12**: HTTP, WebSocket, and gRPC admin routes enforce `dispatch_request` admin checks.
- [x] **R-13**: Cross-scope access is a documented non-tenant namespace design (`SPEC.md:23`).
- [x] **R-14**: Restore staging uses PID + nanosecond timestamp + atomic counter (`crates/storkv-core/src/backup/restore/staging.rs:45-60`).
- [x] **R-15**: Redis `FLUSHDB`/`FLUSHALL` and Memcached `flush_all` enforce `strict_admin`.

## 7. Final Verification

The audit baseline is `c1f240f2922a3b8e75944a10fc7c5b57c1ed666e` (`2026-11-28`). The `cc14dec` (`2026-11-20`) report is superseded.

Remediation was verified on `wip/security-audit-branch-1` at `1816ae5bb3dc66e42dc954eccb7365530969af84` (`2026-11-30`). All findings `F-01` through `F-11`, leads `N-01` through `N-06`, and hardening items `H-09` and `H-10` are fixed and closed. Each item has a regression test or an existing test that covers the fixed behavior:

- `F-01`: `tests/compaction/leveled.rs` plus the unit test `compaction::leveled::tests`.
- `F-02` and `F-03`: `tests/ffi/api.rs`. The tests are `malformed_slices_and_out_pointers_are_rejected` and `watch_close_is_safe_while_next_blocks`.
- `F-04`: `backup::sink_pipe::archive::tests` (`unix` only).
- `F-05`: `tests/backup_watch/restore.rs` (`unix` only).
- `F-06`: `tests/compaction/snapshots.rs` pins a snapshot across TTL expiry, and `tests/compaction/leveled.rs` checks the L0 to L1 merge.
- `F-07`, `F-08`, and `H-09`: `tests/transports/http.rs`.
- `F-09`: `tests/chaos/compaction.rs`.
- `F-10`: `tests/compat/etcd_leases_txn.rs`.
- `F-11`: `tests/compat/redis_auth.rs`.
- `N-01`: `tests/compat/replica.rs`.
- `N-02` and `N-03`: `tests/server/replication.rs`.
- `N-04`: `tests/sdk/cache.rs` covers server-side TTL enforcement in the cache. The atomic `get_with_meta` read is verified by code inspection.
- `N-06`: the expired-cursor reset is verified by code inspection. A live test needs a truncated WAL and is not added.
- `N-05`: `tests/backup_watch/watch.rs`.
- `H-10`: `tests/transports/tls_auth_matrix.rs` and `tests/transports/uri.rs`.

The `2026-12-02` follow-up pass added these checks:

- `F-12`: `tests/server/config/startup.rs` (`empty_inline_admin_token_fails_fast`, `empty_admin_token_file_fails_fast`).
- `F-13`: documentation-only; `cargo xtask docs-lint` passes.
- `cargo audit --deny warnings`, `cargo deny check`, `cargo fmt --all -- --check`, `cargo xtask check-layout`, `cargo xtask docs-lint`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build --release --locked --workspace`, and `cargo xtask test pr` all exit 0.

Run `cargo xtask test pr` to repeat the workspace verification.

---

<p align="center">
  <picture>
    <source
      media="(prefers-color-scheme: dark)"
      srcset="../../assets/logo-dark.svg"
    />
    <source
      media="(prefers-color-scheme: light)"
      srcset="../../assets/logo-light.svg"
    />
    <img alt="StorKV" src="../../assets/logo-dark.svg" width="240" />
  </picture>
</p>
