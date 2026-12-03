<p align="left">
  <img alt="StorKV" src="../../assets/logo.svg" width="44" height="44" />
</p>

# StorKV Security Audit

## 1. Audit Metadata

| Field             | Value                                                                 |
| :---------------- | :-------------------------------------------------------------------- |
| Project           | StorKV (`storkv`)                                                     |
| Audit date        | 2026-12-02 (third pass; prior remediation verified 2026-11-30)        |
| Branch            | `main`                                                                |
| HEAD commit       | `06056dca7a1a8a4643ebd2b5a4ae7884c7ad0893` (`2026-12-02`)             |
| Audit baseline    | `2c6014cc199064d32c196d41cf6f62a0db7eb873` (`2026-12-02`)             |
| Previous baseline | `c1f240f2922a3b8e75944a10fc7c5b57c1ed666e` (`2026-11-28`)             |
| Method            | Source review, supply-chain tools, and crate-scoped test execution    |
| Constraints       | Phase 2 remediation verified in the working tree. No commit or push.  |
| Outputs           | This report and the `H-11` to `H-13` remediation files.                |

This audit uses the Cloudflare `security-audit` bar. A confirmed finding requires a real trust boundary or a durability and integrity invariant, a verified code path, a missing or defective control, and a bounded impact with explicit preconditions. Defense-in-depth improvements and supply-chain process gaps without a demonstrated exploit are recorded as hardening notes.

This pass re-checked the workspace at `06056dc` (`2026-12-02`). The previous report used `2c6014cc` as `HEAD` and `c1f240f` as the audit baseline. The `cc14dec` (`2026-11-20`) report remains superseded. All prior confirmed findings, leads, and hardening items are carried forward with their original IDs and decisions.

The commits since `2c6014cc` add the terminal startup banner, the background TUI poller, and documentation and asset updates. They add no new network listener, authentication path, binary codec, or persistence writer. No new confirmed finding was identified. Three open hardening items cover the supply chain: a yanked transitive crate, missing automated advisory gates, and an uncommitted lockfile update.

### 1.0 Supply-Chain and Static Checks

| Check                                      | Command                                                                                                      | Exit | Result                                                                                              |
| :----------------------------------------- | :----------------------------------------------------------------------------------------------------------- | ---: | :-------------------------------------------------------------------------------------------------- |
| Rust advisory audit                        | `cargo audit --deny warnings`                                                                                |    0 | `pin-project-lite 0.2.19` is pinned. Zero denied warnings.                                          |
| Rust policy audit                          | `cargo deny check`                                                                                           |    0 | `advisories ok, bans ok, licenses ok, sources ok`. Wildcards, unknown registries, and unknown git sources are denied. |
| Lockfile freshness                         | `cargo metadata --locked --format-version 1 > /dev/null`                                                     |    0 | No lockfile drift.                                                                                  |
| TypeScript advisory audit                  | `npm audit` in `bindings/ts`                                                                                 |    0 | `found 0 vulnerabilities`.                                                                          |
| Formatting                                 | `cargo fmt --all -- --check`                                                                                 |    0 | Clean.                                                                                              |
| Layout and panic hygiene                   | `cargo xtask check-layout`                                                                                   |    0 | `check-layout: no violations`.                                                                      |
| Compiler lints                             | `cargo clippy -p storkv-core -p storkv-server -p storkv-tui --tests -- -D warnings`                          |    0 | Clean.                                                                                              |
| Banner regression tests                    | `cargo test -p storkv-core --test banner`                                                                    |    0 | 6 passed.                                                                                           |
| TUI regression tests                       | `cargo test -p storkv-tui --test tui`                                                                        |    0 | 17 passed.                                                                                          |
| Admin-token startup regression test        | `cargo test -p storkv-server --test server empty_inline_admin_token_fails_fast`                              |    0 | 1 passed.                                                                                           |

The `cargo audit` run loaded 1596 advisories and scanned 399 crate dependencies. `pin-project-lite 0.2.19` now resolves at `Cargo.lock:1811-1814`. The crates.io API reported that `0.2.17` was yanked on 2026-12-02 at 16:31 UTC. Release `0.2.19` fixes parser acceptance bugs, including one that can violate the pin drop guarantee. The workspace does not call the `pin-project-lite` macros directly. Its dependents use accepted forms. The check exits 0 with zero denied warnings. The fix is tracked as `H-11`.

The `cargo deny` run prints duplicate-version warnings for crates such as `base64`, `digest`, `getrandom`, and `rand`, and warnings for license allowances that the tree does not encounter. `deny.toml` sets `wildcards = "deny"`, `unknown-registry = "deny"`, and `unknown-git = "deny"`, and keeps `multiple-versions = "warn"`. Workspace path dependencies declare the `0.1.0` version so that the wildcard policy accepts them. The run exits 0. The duplicate warnings are tracked as `B-01`. The tightened policy and the enforced gates are tracked as `H-12`.

Static scans of `crates/*/src` and `xtask/src` found zero `.unwrap()`, `.expect(`, `panic!(`, `todo!(`, or `unimplemented!(` calls. The same scan found zero `TODO`, `FIXME`, `HACK`, or `XXX` markers. A credential scan found zero AWS access-key patterns, zero private-key PEM blocks, and zero hardcoded password, secret, or token assignments. The 134 `unsafe` matches are FFI function and block markers plus identifier text in `backup/manifest/paths.rs`. The new banner and TUI files contain no `unsafe` code.

Phase 2 updates `Cargo.lock`. It moves `pin-project-lite` to `0.2.19` and keeps the `crossterm` edge for `storkv-core`. `crates/storkv-core/Cargo.toml:47` requires `crossterm`, and the updated lock now records it. The `.github/workflows/ci.yml` locked metadata check (`cargo metadata --locked --format-version 1 > /dev/null`) makes lockfile drift fail CI without a build. The fix is tracked as `H-13`.

### 1.0.1 Deferred Low and Informational Backlog

- [ ] **B-01 (Duplicate crates and unused license allowances)**: `cargo deny` reports duplicate versions of `base64`, `block-buffer`, `cpufeatures`, `crypto-common`, `digest`, `foldhash`, `getrandom`, `hashbrown`, `prettyplease`, `r-efi`, `rand`, and `rand_core`, plus license allowances that the tree does not encounter. The policy is `warn` and the check exits 0. No security impact today.
- [ ] **B-02 (Secret-bearing `Debug` derives)**: `Args` and `FileConfig` derive `Debug` and hold admin-token and Redis-password fields. Neither value is logged today. Remove or redact the derives in `v0.1.1`.
- [ ] **B-03 (FFI handle-cell trust)**: `acquire` trusts any aligned caller pointer before it reads the handle cell (`crates/storkv-ffi/src/handles.rs:128-139`). The C ABI contract requires a pointer from the matching `allocate`. A live-handle registry is a larger change.
- [ ] **B-04 (Callback transaction disposal)**: `storkv_tx_run` disposes the callback transaction handle when the callback returns. The documented contract is synchronous callback use. An asynchronous use is caller error.
- [ ] **B-05 (Redis re-authentication state)**: A failed Redis `HELLO ... AUTH` leaves an already-authenticated session authenticated. This matches Redis re-authentication behavior and does not grant new access.
- [ ] **B-06 (`CreateScope` admin classification)**: `CreateScope` is a data-plane write, not an admin-only request under `strict_admin`. Scope creation is a documented data-plane operation. `DropScope` remains admin-only.

### 1.1 Severity Counts

| Severity            | Open (`[ ]`) | Resolved (`[x]`) |
| :------------------ | -----------: | ---------------: |
| `CRITICAL`          |            0 |                1 |
| `HIGH`              |            0 |                3 |
| `MEDIUM`            |            0 |                5 |
| `LOW`               |            0 |                4 |
| **Total confirmed** |        **0** |           **13** |

| Other class                 | Open (`[ ]`) | Closed / Verified (`[x]`) |
| :-------------------------- | -----------: | ------------------------: |
| `NEEDS_VALIDATION`          |            0 |                         6 |
| `HARDENING_NOTE`            |            0 |                        13 |
| `DEFERRED_BACKLOG`          |            6 |                         0 |
| `CLOSED_FROM_PREVIOUS`      |            0 |                         5 |
| `REJECTED`                  |            0 |                        18 |

The report contains 6 open checklist items and 55 closed checklist items, including the 19 resolved finding and lead headings. The open confirmed severity counts are all zero. The 6 open items are the deferred backlog entries `B-01` through `B-06`. The hardening notes `H-11` through `H-13` are now closed and verified.

### 1.2 Executive Summary

The controls from `F-01` through `F-13` remain implemented at `HEAD`. Spot checks of the current files confirm the compaction retain-by-file-number fix, the FFI `Arc` handle cell and cancellation path, the symlink and restore target checks, the REST merge and scan validation, the etcd lease deadline checks, and the Redis authentication reset.

The new commits add two user-facing components:

1. **Startup and shutdown banner (`crates/storkv-core/src/banner.rs`)**: the renderer uses fixed glyph rows and fixed RGB endpoints. It writes only to a terminal, honors `NO_COLOR`, and uses operator-supplied values that are already validated as listen addresses or fixed transport names.
2. **Background TUI poller (`crates/storkv-tui/src/bin/storkv-top.rs`)**: the poller uses a bounded channel of size one, a five-second fetch timeout, a cancellation flag, and `JoinHandle::abort`. A stalled server cannot block the input loop or grow an unbounded queue.

The audit found no new exploitable code path. Phase 2 resolved and verified the three supply-chain hardening items:

- `H-11`: `pin-project-lite` now resolves to `0.2.19`, and `cargo audit --deny warnings` exits 0.
- `H-12`: the PR tier and CI run `cargo audit --deny warnings` and `cargo deny check`, and `deny.toml` denies wildcards, unknown registries, and unknown git sources.
- `H-13`: `Cargo.lock` records the `crossterm` edge for `storkv-core`, and CI runs `cargo metadata --locked --format-version 1 > /dev/null` so lockfile drift fails without a build.

## 2. Architecture and Trust-Boundary Map

### 2.1 Untrusted Entrypoints

| Entrypoint                            | Code                                                                                                                                                  | Privilege gate                                                                                          |
| :------------------------------------ | :---------------------------------------------------------------------------------------------------------------------------------------------------- | :------------------------------------------------------------------------------------------------------ |
| Native TCP, TLS, and UDS (`STORKPRT`) | `crates/storkv-server/src/server/listener.rs:20-158`; `crates/storkv-server/src/tls.rs:23-110`; `crates/storkv-proto/src/frame.rs:11-12`             | `is_admin` comes from the listener. Native TLS uses Rustls PEM certificates and optional client CAs.     |
| HTTP REST and JSON-RPC                | `crates/storkv-server/src/transports/http.rs:55-120`; `rest_data/key.rs:114-234`; `rest_data/scan.rs:105-175`                                          | `HttpState::is_admin` checks `x-storkv-admin-token` or a bearer token. Data routes call `state.dispatch`. |
| WebSocket binary and JSON-RPC         | `crates/storkv-server/src/transports/ws/session/routing.rs:35-80`; `crates/storkv-server/src/transports/ws/session.rs:81-160`                          | Token check at upgrade. Requests call `dispatch_request`.                                               |
| gRPC data and admin                   | `crates/storkv-server/src/transports/grpc.rs:52-96`; `crates/storkv-server/src/transports/grpc/service/data.rs`                                        | Metadata token check. Data methods call `dispatch`.                                                     |
| Redis RESP2/RESP3                     | `crates/storkv-server/src/compat/redis.rs:33-70`; `crates/storkv-server/src/compat/redis/commands_client.rs:17-80`                                     | Optional password `AUTH` with `ConstantTimeEq`. Replica write gate.                                     |
| Memcached ASCII                       | `crates/storkv-server/src/compat/memcached.rs:20-60`                                                                                                  | No authentication. Replica write gate.                                                                  |
| etcd v3 JSON                          | `crates/storkv-server/src/compat/etcd_http.rs`; `crates/storkv-server/src/compat/etcd_http/kv.rs:17-150`; `lease_registry.rs:75-180`                  | No authentication. In-memory lease table. Replica write gate.                                           |
| C ABI (`storkv-ffi`)                  | `crates/storkv-ffi/src/pool.rs`, `watch.rs`, `transaction.rs`, `handles.rs`, `scope/put_if.rs`, `types.rs`                                              | Caller-owned raw pointers and opaque handles across C, C++, Python, Java, and TypeScript bindings.       |
| Backup pipe and restore pipelines     | `crates/storkv-core/src/backup/sink_pipe/process.rs:52-110`; `archive.rs:137-170`; `restore/staging.rs:37-85`; `manifest/paths.rs:22-90`               | Operator-configured command pipe and backup or restore directories.                                      |
| Storage compaction and backpressure   | `crates/storkv-core/src/compaction/leveled.rs:19-182`; `compaction/leveled_select.rs:38-68`; `db_ops/compaction_apply.rs:15-53`                          | Background and foreground flush and compaction with write-stall watermarks.                             |
| TUI dashboard (`storkv-top`)          | `crates/storkv-tui/src/bin/storkv-top.rs:28-120`; `crates/storkv-tui/src/args.rs:12-24`; `crates/storkv-tui/src/poller.rs:48-120`                       | Local operator tool. Optional `--admin-token` performs the native admin handshake.                       |

### 2.2 Principals and Boundaries

| Principal                      | Resource                          | Control                                                                                                                             |
| :----------------------------- | :-------------------------------- | :---------------------------------------------------------------------------------------------------------------------------------- |
| Non-admin network client       | Admin-only request set            | `dispatch_request` at `crates/storkv-server/src/dispatch.rs:26-34`; set at `crates/storkv-proto/src/request/types/methods.rs:10-23` |
| Admin listener or token holder | Global state and backup internals | `strict_admin` and `TransportOptions::grants_admin` at `crates/storkv-server/src/transports.rs:61-83`                               |
| Local user                     | Native admin Unix socket          | Parent `0700` and socket `0600` at `crates/storkv-server/src/bin/storkvd.rs:161-172`                                                |
| Any client                     | Scope data                        | Logical namespace (`SPEC.md:23`), not a security tenant                                                                             |
| Redis client                   | Redis session state               | `AUTH` verified with `subtle::ConstantTimeEq` (`commands_client.rs:36-52, 107-109`)                                                 |
| Backup or restore operator     | Backup root, target dir, pipe cmd | Path confinement (`manifest/paths.rs`), symlink checks (`staging.rs`), child process spawn (`process.rs`)                           |
| C or FFI caller                | Opaque handles and slices         | Null and alignment checks, `catch_unwind` guards, `Arc` handle cells, and `try_as_bytes` (`types.rs:97-107`)                        |
| Local TUI operator             | Dashboard and shutdown summary    | Terminal-only output, optional admin token, bounded snapshot channel, and fetch timeout                                              |

### 2.3 Coverage Ledger

| Area                          | Files reviewed                                                                                                                      | Result                                                                  |
| :---------------------------- | :---------------------------------------------------------------------------------------------------------------------------------- | :---------------------------------------------------------------------- |
| Panic and marker hygiene      | Workspace-wide `rg` across `crates/*/src` and `xtask/src`                                                                            | Clean: 0 panics or unwraps in production code, 0 TODO or FIXME markers  |
| New banner component          | `crates/storkv-core/src/banner.rs`, `banner/gradient.rs`, `lib.rs`                                                                    | No new finding. `H-14` not raised because inputs are fixed or validated. |
| New TUI polling and input     | `crates/storkv-tui/src/bin/storkv-top.rs`, `input.rs`, `args.rs`, `lib.rs`                                                            | No new finding. Bounded channel and timeout confirmed.                  |
| Server startup and config     | `crates/storkv-server/src/bin/storkvd/{args,main,startup}.rs`                                                                        | `F-12` fix confirmed. Banner order and empty-password rejection checked. |
| Supply chain                  | `Cargo.lock`, `Cargo.toml`, `deny.toml`, `.github/workflows/ci.yml`, `xtask/src/test_runner.rs`                                       | `H-11`, `H-12`, `H-13`.                                                 |
| Compaction and backpressure   | `crates/storkv-core/src/compaction/leveled.rs`, `leveled_select.rs`, `db_ops/compaction_apply.rs`                                     | `F-01`, `F-06`, and `F-09` fixes confirmed.                             |
| FFI C ABI                     | `crates/storkv-ffi/src/{handles,types,transaction,watch,pool}.rs`, `scope/{put_if,read,write}.rs`                                     | `F-02` and `F-03` fixes confirmed. `R-18` records the unsafe accessor.   |
| Backup pipe and restore       | `crates/storkv-core/src/backup/sink_pipe/{process,archive}.rs`, `restore/staging.rs`, `manifest/paths.rs`                             | `F-04`, `F-05`, `H-01` to `H-03` confirmed.                             |
| HTTP REST data handlers       | `crates/storkv-server/src/transports/http/{http,rest_data/key,rest_data/scan}.rs`                                                    | `F-07`, `F-08`, and `H-09` confirmed.                                   |
| Redis and etcd compatibility  | `crates/storkv-server/src/compat/redis/commands_client.rs`, `compat/etcd_http/lease_registry.rs`                                      | `F-10` and `F-11` confirmed. `B-05` remains deferred.                   |
| Native TLS                    | `crates/storkv-server/src/tls.rs`                                                                                                    | `C-02` and `H-04` confirmed.                                            |
| Admin and replica gates       | `crates/storkv-server/src/transports.rs`, `dispatch.rs`, `request/types/methods.rs`                                                   | `R-11`, `R-12`, and `N-01` confirmed.                                   |

## 3. Confirmed Findings

### - [x] F-01: Concurrent L0 flush wipeout during leveled compaction

| Field    | Value                                        |
| :------- | :------------------------------------------- |
| Verdict  | `CONFIRMED`                                  |
| Severity | `CRITICAL`                                   |
| Boundary | Storage engine durability and data integrity |
| Status   | Resolved                                     |

**Locations**

- `crates/storkv-core/src/compaction/leveled.rs:19-40`
- `crates/storkv-core/src/compaction/leveled.rs:156-182`

**Description**

`compact_leveled` selects source files, writes the merged SSTable, and then calls `apply_compaction_result`. The old implementation cleared the entire `LEVEL_ZERO` vector under the write lock. A concurrent flush that appended a new L0 file during SSTable I/O was silently removed. The current implementation builds a `HashSet<u64>` of compacted file numbers and calls `files.retain(|file| !compacted.contains(&file.file_num))` on every level. L0 files that are not in `sources` stay in place.

**Impact**

Any MemTable flush that completed while an L0 to L1 compaction was in progress could lose its SSTable from `scope.sst_levels`, causing silent loss of committed writes. The fix removes that risk.

**Preconditions**

- `LEVEL_ZERO` reaches `LEVEL_ZERO_TRIGGER`.
- A foreground or background flush completes while `compact_leveled` is reading or writing SSTables.

**Recommendation**

Keep the file-number retention logic and keep the regression test that appends a concurrent L0 file during compaction.

### - [x] F-02: FFI aliased `&mut` undefined behavior and unvalidated raw pointer slices

| Field    | Value                   |
| :------- | :---------------------- |
| Verdict  | `CONFIRMED`             |
| Severity | `HIGH`                  |
| Boundary | C ABI FFI memory safety |
| Status   | Resolved                |

**Locations**

- `crates/storkv-ffi/src/handles.rs:53-80`
- `crates/storkv-ffi/src/transaction.rs:60-120`
- `crates/storkv-ffi/src/types.rs:97-144`

**Description**

The old `tx_from_raw` helper used `#[allow(clippy::mut_from_ref)]` and produced unsynchronized `&mut` references to one transaction. The current `TxHandle` stores its source in a `Mutex<TxSource>` and exposes `with_transaction`, which serializes all access. `storkv_tx_begin` and `storkv_tx_run` check output-pointer alignment. `StorkvSlice::try_as_bytes` rejects null data with a non-zero length, misaligned data, and lengths above `isize::MAX`.

**Impact**

Misaligned caller pointers, oversized slice lengths, or concurrent FFI calls on one transaction handle previously caused immediate Rust undefined behavior. The mutex and validation checks remove the aliasing and malformed-slice paths.

**Preconditions**

- A C, C++, Python, Java, or TypeScript caller passes an unaligned pointer, an invalid `StorkvSlice` in `StorkvPutCondition::expected_value`, or uses one `StorkvTxHandle` from two threads.

**Recommendation**

Keep the mutex-backed transaction source and the `try_as_bytes` validation. Keep the FFI regression tests for malformed slices and output pointers.

### - [x] F-03: Cross-thread FFI handle close race causes use-after-free

| Field    | Value                              |
| :------- | :--------------------------------- |
| Verdict  | `CONFIRMED`                        |
| Severity | `HIGH`                             |
| Boundary | C ABI FFI concurrency and lifetime |
| Status   | Resolved                           |

**Locations**

- `crates/storkv-ffi/src/handles.rs:113-160`
- `crates/storkv-ffi/src/watch.rs:139-168`
- `crates/storkv-ffi/src/pool.rs:92-100, 180-182`

**Description**

Each opaque handle now points to a `HandleCell<T>` that holds `Mutex<Option<Arc<T>>>`. Every FFI call clones the `Arc` before it runs. A close call takes the `Arc` out of the cell and drops the cell only when the handle is short-lived. `storkv_watch_close` notifies waiters, and `next_with_timeout` selects on the cancel notification. A blocked `storkv_watch_next` returns `Closed` instead of reading freed memory.

**Impact**

Closing a watch, scope, or pool handle from a shutdown thread while an operation was in flight could free memory still borrowed by `exec`. The `Arc` lifetime and cancel path remove that use-after-free.

**Preconditions**

- A multi-threaded FFI consumer closes a watch, pool, or scope handle while another thread uses the same handle.

**Recommendation**

Keep the `Arc` handle-cell lifecycle and the `watch_close` cancel test.

### - [x] F-04: Symlink traversal in command-pipe backup archive collection

| Field    | Value                                    |
| :------- | :--------------------------------------- |
| Verdict  | `CONFIRMED`                              |
| Severity | `HIGH`                                   |
| Boundary | Backup archive confinement (`sink_pipe`) |
| Status   | Resolved                                 |

**Locations**

- `crates/storkv-core/src/backup/sink_pipe/archive.rs:137-170`

**Description**

`collect_entries` now calls `std::fs::symlink_metadata` for each child. It rejects symbolic links with `StorkvError::BackupCorruption`, rejects special files, and recurses only into real directories. The previous `Path::is_dir()` check followed symbolic links and read files outside the backup root.

**Impact**

A symbolic link inside a backup tree can no longer stream arbitrary host files into the backup archive pipe.

**Preconditions**

- Command-pipe backup runs on a directory tree that contains a symlinked file or directory.

**Recommendation**

Keep the `symlink_metadata` walk and the `unix` regression test.

### - [x] F-05: TOCTOU recursive deletion and symlink hazard in restore `prepare_target`

| Field    | Value                            |
| :------- | :------------------------------- |
| Verdict  | `CONFIRMED`                      |
| Severity | `MEDIUM`                         |
| Boundary | Restore target filesystem safety |
| Status   | Resolved                         |

**Locations**

- `crates/storkv-core/src/backup/restore/staging.rs:37-55`

**Description**

`prepare_target` now inspects `symlink_metadata`, returns `Ok(())` on `NotFound`, rejects symlinks and non-directories, verifies that the directory is empty, and removes it with `std::fs::remove_dir`. The kernel removes only an empty real directory. The previous `exists()` plus `remove_dir_all()` sequence allowed a concurrent swap to redirect a recursive delete.

**Impact**

A concurrent process or symlink swap can no longer turn restore cleanup into an unguarded recursive delete of an arbitrary directory.

**Preconditions**

- Restore runs against an existing empty target path while another process can modify or replace the target.

**Recommendation**

Keep the `remove_dir` path and the `unix` restore regression test.

### - [x] F-06: Leveled compaction drops MVCC-visible TTL entries and leaves overlapping L1 ranges

| Field    | Value                                      |
| :------- | :----------------------------------------- |
| Verdict  | `CONFIRMED`                                |
| Severity | `MEDIUM`                                   |
| Boundary | MVCC snapshot isolation and LSM compaction |
| Status   | Resolved                                   |

**Locations**

- `crates/storkv-core/src/compaction/leveled.rs:89`
- `crates/storkv-core/src/compaction/leveled_select.rs:38-68`

**Description**

`write_compacted_sstable` now drops an expired entry only when `internal_key.seq < gc_safe_seq.get()`. An older MVCC snapshot therefore keeps visibility of a TTL-expired version until the snapshot is safe to collect. `select_sources` now includes overlapping `LEVEL_ONE` files and selects deeper levels when L1 exceeds the file or byte trigger.

**Impact**

An active snapshot created before a key TTL elapsed no longer loses the key when compaction runs. L1 no longer accumulates overlapping ranges indefinitely.

**Preconditions**

- A key with a TTL expires while an older MVCC snapshot is active, or L1 grows past the compaction trigger.

**Recommendation**

Keep the `gc_safe_seq` TTL gate and the L1 selection logic.

### - [x] F-07: HTTP REST `merge` silently converts malformed JSON or unknown `op` into `+1` counter writes

| Field    | Value                                      |
| :------- | :----------------------------------------- |
| Verdict  | `CONFIRMED`                                |
| Severity | `MEDIUM`                                   |
| Boundary | HTTP REST API input validation and integrity |
| Status   | Resolved                                   |

**Locations**

- `crates/storkv-server/src/transports/http/rest_data/key.rs:124-129`
- `crates/storkv-server/src/transports/http/rest_data/key.rs:213-231`

**Description**

`merge` now returns `400 Bad Request` with `invalid_body` when JSON parsing fails. It returns the same status when `"op"` is missing or unrecognized. Each recognized operation validates its required fields, including `operand_b64`, `value`, `bits`, and `delta`. The old fallback converted any unknown or malformed request into a counter increment.

**Impact**

A malformed body or a misspelled operation can no longer mutate a key as an integer `+1` counter.

**Preconditions**

- The HTTP REST transport is enabled and a client sends a malformed merge request.

**Recommendation**

Keep the explicit match arms and the `invalid_body` responses.

### - [x] F-08: HTTP REST `scan` silently degrades invalid base64 bounds into full-scope scans

| Field    | Value                                         |
| :------- | :-------------------------------------------- |
| Verdict  | `CONFIRMED`                                   |
| Severity | `MEDIUM`                                      |
| Boundary | HTTP REST API input validation and availability |
| Status   | Resolved                                      |

**Locations**

- `crates/storkv-server/src/transports/http/rest_data/scan.rs:87-103`
- `crates/storkv-server/src/transports/http/rest_data/scan.rs:119-163`

**Description**

`decode_param` returns `400 Bad Request` with `invalid_query` when a base64 parameter is present but malformed. The scan handler propagates that response for `prefix_b64`, `start_b64`, and `end_b64` instead of falling back to an unbounded scan.

**Impact**

A malformed bound no longer converts a targeted prefix or range query into a full-scope scan.

**Preconditions**

- A client queries the REST scan endpoint with malformed base64 in a bound parameter.

**Recommendation**

Keep the `decode_param` error path and the REST regression tests.

### - [x] F-09: Compaction cleanup aborts cache invalidation and write-stall wakeups on first file removal error

| Field    | Value                                           |
| :------- | :---------------------------------------------- |
| Verdict  | `CONFIRMED`                                     |
| Severity | `LOW`                                           |
| Boundary | Storage engine availability and cache coherence |
| Status   | Resolved                                        |

**Locations**

- `crates/storkv-core/src/db_ops/compaction_apply.rs:35-53`

**Description**

After the manifest edit is durable, `apply_compaction_edit` iterates every obsolete file number. It invalidates the block cache for each file and ignores individual removal errors with `let _ = scope.fs.remove_file(&path)`. It calls `self.notify_write_stall()` after the loop on every successful manifest commit.

**Impact**

A transient file-removal error no longer leaves stale blocks cached or keeps stalled writers parked until the relief interval.

**Preconditions**

- `scope.fs.remove_file` returns an error on an obsolete SSTable after the manifest commit.

**Recommendation**

Keep the best-effort removal loop and the unconditional write-stall notification.

### - [x] F-10: etcd `LeaseRegistry` resurrects expired leases and allows stale `lease_for` ownership

| Field    | Value                              |
| :------- | :--------------------------------- |
| Verdict  | `CONFIRMED`                        |
| Severity | `LOW`                              |
| Boundary | etcd compatibility lease semantics |
| Status   | Resolved                           |

**Locations**

- `crates/storkv-server/src/compat/etcd_http/lease_registry.rs:88-118`
- `crates/storkv-server/src/compat/etcd_http/lease_registry.rs:166-179`

**Description**

`lease_for` checks `lease.deadline_ms > now_ms()` and removes expired entries before it returns `0`. `refresh` accepts a keepalive only when the current deadline is still in the future. `set_key_lease` rejects a missing or expired non-zero lease. The registry also evicts expired leases on grant.

**Impact**

Clients can no longer observe keys attached to expired leases or keep an expired lease alive with a late refresh.

**Preconditions**

- A lease passes its deadline and a `lease_for`, `refresh`, or `set_key_lease` call arrives before the periodic sweep.

**Recommendation**

Keep the deadline checks and the etcd lease regression test.

### - [x] F-11: Redis `AUTH` retains authenticated state on failed re-authentication and `CLIENT SETNAME ""` does not clear name

| Field    | Value                                 |
| :------- | :------------------------------------ |
| Verdict  | `CONFIRMED`                           |
| Severity | `LOW`                                 |
| Boundary | Redis protocol session authentication |
| Status   | Resolved                              |

**Locations**

- `crates/storkv-server/src/compat/redis/commands_client.rs:17-52`
- `crates/storkv-server/src/compat/redis/commands_client.rs:55-80`

**Description**

`auth` sets `self.authenticated = false` on a failed credential check. `verify_credentials` evaluates the username bit and the constant-time password comparison before the final branch. `client_command` sets `self.client_name = None` when `CLIENT SETNAME ""` is received.

**Impact**

A pooled connection that re-authenticates with invalid credentials no longer keeps prior privileges. Username validation no longer leaks timing through an early exit. An empty client name now clears the stored name.

**Preconditions**

- Redis password authentication is configured and a client sends a second `AUTH` command or an empty `CLIENT SETNAME`.

**Recommendation**

Keep the state reset and the constant-time comparison. Keep the Redis authentication regression test.

### - [x] F-12: Empty inline admin token and empty Redis password are accepted

| Field    | Value                                 |
| :------- | :------------------------------------ |
| Verdict  | `CONFIRMED`                           |
| Severity | `MEDIUM`                              |
| Boundary | Admin authentication and Redis `AUTH` |
| Status   | Resolved                              |

**Locations**

- `crates/storkv-server/src/bin/storkvd/startup.rs:63-95`
- `crates/storkv-server/src/bin/storkvd/main.rs:36-42`

**Description**

`resolve_admin_token` rejects a whitespace-only inline token. It rejects an empty token file. The daemon treats an empty `--redis-password` as unset before it falls back to the admin token. The old path produced `Some("")`, which made `tokens_match("", "")` accept an empty header and made an empty Redis `AUTH` password succeed.

**Impact**

An operator who passes an empty token can no longer start a daemon that accepts empty admin credentials or empty Redis passwords.

**Preconditions**

- Startup uses `--admin-token ""`, `STORKV_ADMIN_TOKEN=""`, or an empty token file.

**Recommendation**

Keep the startup rejection and the `empty_inline_admin_token_fails_fast` and `empty_admin_token_file_fails_fast` tests.

### - [x] F-13: Security documentation drift for admin token and banner flags

| Field    | Value                            |
| :------- | :------------------------------- |
| Verdict  | `CONFIRMED`                      |
| Severity | `LOW`                            |
| Boundary | Operator security documentation  |
| Status   | Resolved                         |

**Locations**

- `docs/operations/configuration.md:16, 29-30, 236, 268, 280`
- `docs/operations/tls-and-authentication.md:62-78`
- `docs/reference/cli-storkvctl.md`

**Description**

The configuration guide now lists `--no-banner`, `--admin-token`, and `--admin-token-file`. It states that startup rejects an empty inline admin token and that an empty Redis password falls back to the admin token. The TLS and authentication guide records the `AuthenticateAdmin` handshake for native clients. The `storkvctl` reference no longer denies every environment variable.

**Impact**

Operators can follow the documented admin and banner behavior without configuring an empty credential or assuming that native admin access is header-based.

**Preconditions**

- An operator reads the configuration or authentication documentation.

**Recommendation**

Keep the documentation aligned with the startup code and run `cargo xtask docs-lint` after documentation changes.

## 4. Leads Requiring Verification

### - [x] N-01: Compatibility listeners bypass replica write rejection

- **Locations**: `crates/storkv-server/src/compat/redis/commands_strings.rs`, `crates/storkv-server/src/compat/redis/commands_keys.rs`, `crates/storkv-server/src/compat/memcached/commands/store.rs`, `crates/storkv-server/src/compat/memcached/commands/modify.rs`, `crates/storkv-server/src/compat/etcd_http.rs`.
- **Action**: Verified that a shared replica role guard rejects writes on `--role replica` with Redis `READONLY`, Memcached `SERVER_ERROR`, and etcd `NotPrimary`. Regression coverage is in `tests/compat/replica.rs`.

### - [x] N-02: Replica recovery from an expired replication cursor

- **Locations**: `crates/storkv-server/src/server/session.rs:141-204`, `crates/storkv-client/src/backend.rs:96-107`, `crates/storkv-server/src/replication.rs:37-50`.
- **Action**: Verified that `start_replication` and `Backend::start_replication` agree on the `Response::Empty` and `Response::ReplicationSnapshot` ordering. Regression coverage is in `tests/server/replication.rs`.

### - [x] N-03: Replication snapshot drops TTL and stale-key state

- **Locations**: `crates/storkv-core/src/db_ops/replication.rs:86-131`.
- **Action**: Verified that `replication_snapshot` and `apply_replication_snapshot` preserve `expires_at_ms` and remove keys and scopes that are absent from the snapshot. Regression coverage is in `tests/server/replication.rs`.

### - [x] N-04: SDK cache remote watch `PutWithTtl` propagation and two-round-trip `get` race

- **Locations**: `crates/storkv-sdk/src/scope/cached.rs:25-36`, `crates/storkv-sdk/src/cache/events.rs:28-43`.
- **Action**: Verified that `Scope::get` uses `key_meta` and stores the server expiry, and that remote `PutWithTtl` watch events propagate `expires_at_ms`. The atomic single-round-trip read is verified by code inspection and `tests/sdk/cache.rs`.

### - [x] N-05: Stalled watch streams can exhaust the blocking pool

- **Locations**: `crates/storkv-server/src/server/session.rs:94-114`, `crates/storkv-server/src/transports/grpc/service/watch.rs:32-52`, `crates/storkv-server/src/transports/ws/session/watch.rs:48-67`.
- **Action**: Verified that watch forwarders use bounded channels and evict slow consumers. Regression coverage is in `tests/backup_watch/watch.rs`.

### - [x] N-06: Networked SDK cache watcher cannot recover from an expired cursor

- **Locations**: `crates/storkv-sdk/src/watch/invalidator.rs:61-101`.
- **Action**: Verified that `WatchCursorExpired` resets `next_seq` and clears stale cache entries once instead of thrashing. The reset path is verified by code inspection. A live test needs a truncated WAL and is not added.

## 5. Hardening Notes and API Parity Items

- [x] **H-01 (Command-pipe environment, timeout, and `stderr` masking)**: `crates/storkv-core/src/backup/sink_pipe/process.rs:11-110` clears the inherited environment, restores only an allowlist, enforces a configurable timeout, and reads `stderr` before it reports an early child exit.
- [x] **H-02 (Command-pipe streaming and path length check)**: `crates/storkv-core/src/backup/sink_pipe/archive.rs:26-170` uses `u32::try_from(path_bytes.len())` and streams archive entries with a 64 KiB copy buffer.
- [x] **H-03 (Backup path control characters, Windows device names, and `symlink_metadata`)**: `crates/storkv-core/src/backup/manifest/paths.rs:22-90` rejects control characters, absolute paths, parent segments, and reserved device names. `restore/staging.rs:104-116` uses `symlink_metadata` in `directory_size`.
- [x] **H-04 (Native TLS mTLS option and multi-key PEM rejection)**: `crates/storkv-server/src/tls.rs:23-157` provides `load_mtls_server_config` and `load_mtls_acceptor`, verifies client certificates, and rejects PEM files with multiple private keys.
- [x] **H-05 (FFI strict UTF-8 validation and out-parameter initialization)**: `crates/storkv-ffi/src/pool.rs:11-20, 109-127` validates with `CStr::to_str` and initializes `*out_closed = 0` before the handle check.
- [x] **H-06 (Write backpressure single-flight flush and compaction relief)**: `crates/storkv-core/src/db_ops/backpressure.rs` adds a single-flight flush guard, flushes the largest MemTables first, and permits foreground compaction relief.
- [x] **H-07 (Streaming k-way compaction merge)**: `crates/storkv-core/src/compaction/merge.rs` replaces full `BTreeMap` materialization with a streaming k-way merge.
- [x] **H-08 (etcd `LeaseRegistry` index and eviction)**: `crates/storkv-server/src/compat/etcd_http/lease_registry.rs:24-180` adds a key-to-lease index, `evict_expired`, and safe `next_id` wraparound.
- [x] **H-09 (HTTP REST, `AsyncClient`, and `Scope` parity)**: `rest_data/key.rs:114-234` exposes `put_if`, `key_meta`, and `get_and_touch`; `rest_data/scan.rs:20-175` wires `limit`, `reverse`, and `keys_only`; `storkv-client` and `storkv-sdk` expose matching options.
- [x] **H-10 (Client-side `storkvs://` TLS and Redis `HELLO` role)**: `crates/storkv-client/src/uri.rs` and `transport.rs` accept `storkvs://`, and `crates/storkv-server/src/compat/redis/commands_server.rs` reports the configured role.
- [x] **H-11 (Yanked `pin-project-lite` 0.2.17)**: `Cargo.lock:1811-1814` now pins `pin-project-lite 0.2.19`, which replaces the version that crates.io yanked on 2026-12-02 at 16:31 UTC. Release `0.2.19` fixes parser acceptance bugs, including one that can violate the pin drop guarantee. The update used `cargo update -p pin-project-lite --precise 0.2.19`, and `cargo audit --deny warnings` exits 0.
- [x] **H-12 (Supply-chain checks are not enforced)**: `xtask/src/test_runner.rs` runs `cargo audit --deny warnings` and `cargo deny check` in the shared `checks` path, so `cargo xtask test fast`, `pr`, and `all` enforce both. `.github/workflows/ci.yml` runs `cargo xtask test pr`, which inherits the gates. `deny.toml` sets `wildcards = "deny"`, `unknown-registry = "deny"`, and `unknown-git = "deny"`, and keeps `multiple-versions = "warn"` for `B-01`. The workspace path dependencies in `Cargo.toml` declare `version = "0.1.0"` so the wildcard policy accepts them. `cargo deny check` exits 0.
- [x] **H-13 (Committed lockfile is stale)**: `crates/storkv-core/Cargo.toml:47` requires `crossterm`, and the updated `Cargo.lock` records that dependency edge under `storkv-core`. `.github/workflows/ci.yml` enforces lockfile sync with `cargo metadata --locked --format-version 1 > /dev/null` so lock drift fails CI with no compilation overhead. The check exits 0 in the working tree.

## 6. Closed and Rejected Candidates

### Closed Since Baseline

- [x] **C-01 (Local SDK cache TTL storage)**: `crates/storkv-sdk/src/scope/cached.rs:25-36, 91-93` stores server `expires_at_ms` values and TTL values in the local cache. Residual watch propagation is covered by `N-04`.
- [x] **C-02 (Native listener TLS)**: `crates/storkv-server/src/tls.rs:23-110` implements Rustls PEM certificate and private-key loading with ALPN `b"storkv"` and optional mTLS.
- [x] **C-03 (Redis `AUTH`)**: `crates/storkv-server/src/compat/redis/commands_client.rs:17-52, 107-109` implements `AUTH` with constant-time password verification. Failed re-authentication is covered by `F-11`.
- [x] **C-04 (Production panic macro ban)**: The workspace scan finds zero `.unwrap()`, `.expect(`, `panic!(`, `todo!`, or `unimplemented!` calls in `crates/*/src` and `xtask/src`.
- [x] **C-05 (Code marker ban)**: The workspace scan finds zero `TODO`, `FIXME`, `HACK`, `XXX`, `BUG`, or `#[ignore]` markers in production source.

### Rejected Candidates

- [x] **R-01**: Watch and replication queues are bounded (`crates/storkv-core/src/watch.rs:6-13`; `replication.rs:6-13`).
- [x] **R-02**: Repeated watch and replication requests stop prior tasks (`crates/storkv-server/src/server/session.rs:76, 140, 214-224`).
- [x] **R-03**: Redis inline commands enforce `MAX_INLINE_LINE_LEN` (`crates/storkv-server/src/compat/redis/codec_decode/parse.rs:8-12`).
- [x] **R-04**: Redis glob matching is iterative with `MAX_GLOB_PATTERN_LEN` (`crates/storkv-server/src/compat/redis/helpers/glob.rs:5-77`).
- [x] **R-05**: Consistency is scoped per connection (`crates/storkv-server/src/server/consistency.rs:5-37`).
- [x] **R-06**: The SDK cache invalidates a scope on `Merge` and `DeleteRange` (`crates/storkv-sdk/src/cache/events.rs:32-36`).
- [x] **R-07**: The native admin Unix socket sets a `0700` parent and a `0600` socket (`crates/storkv-server/src/bin/storkvd.rs:161-172`).
- [x] **R-08**: Backup manifest paths reject `..`, absolute paths, and drive letters (`crates/storkv-core/src/backup/manifest/paths.rs:22-90`).
- [x] **R-09**: WAL and SSTable decompression enforce `MAX_VAL_LEN` caps (`crates/storkv-core/src/wal/codec.rs:135-147`; `sstable/footer.rs:156-199`).
- [x] **R-10**: Frame decoding enforces `MAX_FRAME_SIZE` (`crates/storkv-proto/src/frame.rs:11-12`).
- [x] **R-11**: Admin token comparison uses constant-time XOR accumulation (`crates/storkv-server/src/transports.rs:72-83`).
- [x] **R-12**: HTTP, WebSocket, and gRPC admin routes enforce `dispatch_request` admin checks (`crates/storkv-server/src/dispatch.rs:26-34`).
- [x] **R-13**: Cross-scope access is a documented non-tenant namespace design (`SPEC.md:23`).
- [x] **R-14**: Restore staging uses a PID, a nanosecond timestamp, and an atomic counter (`crates/storkv-core/src/backup/restore/staging.rs:57-75`).
- [x] **R-15**: Redis `FLUSHDB` and `FLUSHALL` and Memcached `flush_all` enforce `strict_admin`.
- [x] **R-16 (Terminal escape injection)**: The new banner and shutdown summary write ANSI sequences to a terminal. `print_startup_banner` receives `--listen`, which `validate_listen_addrs` parses as a socket address, and fixed transport names (`startup.rs:30-52, 63-95`). `print_shutdown_summary` receives the local `--sock` host and port (`args.rs:18`, `storkv-top.rs:86`). Neither value comes from a network peer, and output is suppressed when standard output is not a TTY (`banner.rs:126-145, 171-190`). No trust boundary is crossed.
- [x] **R-17 (`pin-project-lite` macro unsoundness)**: The `0.2.17` parser bug requires malformed macro input. The workspace does not invoke `pin-project-lite` directly. Its dependents use accepted forms, so the drop-guarantee violation is not reachable here. The crate is still yanked and tracked as `H-11`.
- [x] **R-18 (`StorkvSlice::as_bytes` unchecked unsafe accessor)**: `crates/storkv-ffi/src/types.rs:138-144` keeps a `const unsafe fn as_bytes` with a documented caller contract. All FFI entry points use `try_as_bytes` instead (for example `watch.rs:57`, `scope/write.rs:51`, and `types/put_if.rs:66`). The unchecked accessor has no internal callers, so no checked path can reach it.

## 7. Final Verification

The audit baseline for this pass is `06056dca7a1a8a4643ebd2b5a4ae7884c7ad0893` (`2026-12-02`). The previous baseline is `2c6014cc199064d32c196d41cf6f62a0db7eb873`, and the superseded baseline is `c1f240f2922a3b8e75944a10fc7c5b57c1ed666e`.

Verification state: Phase 2 complete. The updated `Cargo.lock`, `Cargo.toml`, `deny.toml`, `xtask/src/test_runner.rs`, `.github/workflows/ci.yml`, and this report are verified in the working tree and ready to commit. No commit or push was made. `H-11`, `H-12`, and `H-13` are resolved. All confirmed findings (`F-01` through `F-13`), leads (`N-01` through `N-06`), prior hardening items (`H-01` through `H-10`), and the newly closed items `H-11` through `H-13` are verified. The 6 deferred backlog items `B-01` through `B-06` remain open.

### Per-ID Regression Test Mapping

| ID                | Test or control                                                                                            | Status    |
| :---------------- | :--------------------------------------------------------------------------------------------------------- | :-------- |
| `F-01`            | `tests/compaction/leveled.rs` and the `apply_to_levels` retain-by-file-number test.                        | Resolved  |
| `F-02`, `F-03`    | `tests/ffi/api.rs` (`malformed_slices_and_out_pointers_are_rejected`, `watch_close_is_safe_while_next_blocks`). | Resolved  |
| `F-04`            | `backup::sink_pipe::archive` tests, `unix` only.                                                           | Resolved  |
| `F-05`            | `tests/backup_watch/restore.rs`, `unix` only.                                                              | Resolved  |
| `F-06`            | `tests/compaction/snapshots.rs` and `tests/compaction/leveled.rs`.                                         | Resolved  |
| `F-07`, `F-08`    | `tests/transports/http.rs`.                                                                                | Resolved  |
| `F-09`            | `tests/chaos/compaction.rs`.                                                                               | Resolved  |
| `F-10`            | `tests/compat/etcd_leases_txn.rs`.                                                                         | Resolved  |
| `F-11`            | `tests/compat/redis_auth.rs`.                                                                              | Resolved  |
| `F-12`            | `tests/server/config/startup.rs` (`empty_inline_admin_token_fails_fast`, `empty_admin_token_file_fails_fast`). | Resolved  |
| `F-13`            | `cargo xtask docs-lint`.                                                                                   | Resolved  |
| `N-01`            | `tests/compat/replica.rs`.                                                                                 | Verified  |
| `N-02`, `N-03`    | `tests/server/replication.rs`.                                                                             | Verified  |
| `N-04`            | `tests/sdk/cache.rs` plus code inspection of the single-round-trip read.                                   | Verified  |
| `N-05`            | `tests/backup_watch/watch.rs`.                                                                             | Verified  |
| `N-06`            | Code inspection of the expired-cursor reset. A live test needs a truncated WAL.                            | Verified  |
| `H-01` to `H-08`  | Existing suites for backup, FFI, compaction, and etcd leases.                                              | Resolved  |
| `H-09`, `H-10`    | `tests/transports/http.rs`, `tests/transports/tls_auth_matrix.rs`, `tests/transports/uri.rs`.               | Resolved  |
| `H-11`            | `Cargo.lock:1811-1814` pins `pin-project-lite 0.2.19`; `cargo audit --deny warnings` exits 0.              | Resolved  |
| `H-12`            | `deny.toml` deny policy; `xtask/src/test_runner.rs` `checks`; `.github/workflows/ci.yml` PR tier; `cargo deny check` exits 0. | Resolved  |
| `H-13`            | `Cargo.lock` `crossterm` edge; `.github/workflows/ci.yml` lockfile check; `cargo metadata --locked --format-version 1 > /dev/null` exits 0. | Resolved  |

### Exact Verification Commands

- `cargo audit --deny warnings` (exits 0)
- `cargo deny check` (exits 0)
- `npm audit` in `bindings/ts` (exits 0)
- `cargo fmt --all -- --check` (exits 0)
- `cargo xtask check-layout` (exits 0)
- `cargo xtask docs-lint` (exits 0)
- `cargo clippy --workspace --all-targets -- -D warnings` (exits 0)
- `cargo metadata --locked --format-version 1 > /dev/null` (exits 0)
- `cargo xtask test pr` (exits 0)

Phase 2 verification reran the full gate in the working tree. The updated `Cargo.lock` and all remediation files remain uncommitted for human review.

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
