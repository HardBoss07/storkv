<p align="left">
  <img alt="StorKV" src="../../assets/logo.svg" width="44" height="44" />
</p>

# Launch Readiness

## 1. Release Metadata

| Field | Value |
| :---- | :---- |
| Version | `0.1.0` |
| Repository HEAD | `06056dca7a1a8a4643ebd2b5a4ae7884c7ad0893` |
| Audit date | 2026-12-02 |
| Working tree | Launch changes are uncommitted for atomic review |
| Push-to-main CI | `cargo xtask test fast` with no release build |
| Release CI | `.github/workflows/release.yml` on `v*` tags |

## 2. Completeness Matrix

| Subsystem / Protocol / Binding | Implementation | Test coverage | Docs | Notes |
| :----------------------------- | :------------- | :------------ | :--- | :---- |
| WAL and crash recovery | Complete | `tests/wal`, `tests/chaos` | Complete | CRC32C frames, group commit, rotation, fault injection |
| SSTables and block cache | Complete | `tests/format` | Complete | Prefix compression, Bloom filters, LZ4 and zstd, shared cache |
| Leveled and FIFO compaction | Complete | `tests/compaction` | Complete | Background scheduler, backpressure, retain-by-file-number |
| MVCC snapshots and OCC | Complete | `tests/mvcc` | Complete | Snapshot reads, read-set validation, write conflicts |
| Conditional writes and merges | Complete | `tests/mvcc/put_if.rs` | Complete | Absent, present, sequence, and value conditions |
| TTL and retention | Complete | `tests/mvcc/ttl.rs`, `tests/scope/ttl_guardrails.rs` | Complete | Lazy expiry, guardrails, FIFO retention |
| Watch streams | Complete | `tests/backup_watch/watch.rs` | Complete | Resumable sequence cursor |
| Backup and point-in-time restore | Complete | `tests/backup_watch` | Complete | Generations, WAL shipping, verify, offline restore |
| Primary and replica streaming | Complete | `tests/server/replication.rs` | Complete | Strong, bounded-staleness, and eventual levels |
| Native TCP (`storkv://`) | Complete | `tests/transports/native.rs` | Complete | `STORKPRT` v1 framing |
| Native TLS and mTLS (`storkvs://`) | Complete | `tests/transports/tls_auth_matrix.rs` | Complete | Rustls, ALPN, client CA verification |
| Unix domain sockets (`unix://`) | Complete | `tests/client/unix.rs` | Complete | `0700` parent and `0600` socket on Unix |
| HTTP REST (`http://`) | Complete | `tests/transports/http.rs` | Complete | REST routes, metrics route, explicit validation |
| JSON-RPC | Complete | `tests/transports/http.rs` | Complete | `POST /v1/rpc` |
| WebSocket binary and JSON-RPC | Complete | `tests/transports/ws.rs` | Complete | `/v1/ws` multiplexed frames |
| gRPC (`grpc://`) | Complete | `tests/transports/grpc.rs` | Complete | Service and messages in `proto/` |
| Redis RESP2 and RESP3 | Complete | `tests/compat/redis*.rs` | Complete | Strings, keys, collections, transactions, auth, expiry |
| Memcached ASCII | Complete | `tests/compat/memcached.rs` | Complete | Store, modify, flush, replica guard |
| etcd v3 HTTP gateway | Complete | `tests/compat/etcd*.rs` | Complete | KV, lease, transaction, watch |
| Rust `storkv-client` | Complete | `tests/client` | Complete | Async and sync clients, URI parser, transactions |
| Rust `storkv-sdk` | Complete | `tests/sdk` | Complete | Pool, collections, retry, watch, scope cache |
| C ABI `storkv-ffi` | Complete | `tests/ffi`, `bindings/c` | Complete | `repr(C)` layouts, thread-local errors, C header |
| C++ binding | Complete | `bindings/cpp` | Complete | Header-only wrapper over the C ABI |
| Python binding | Complete | `bindings/python/tests` | Complete | `ctypes` context managers |
| Java binding | Complete | `bindings/java` | Complete | FFM API |
| TypeScript binding | Complete | `bindings/ts/tests` | Complete | `koffi` wrapper, typecheck, audit |
| `storkvctl` | Complete | `tests/cli` | Complete | Health, doctor, backup, restore, migrate, YCSB |
| `storkv-top` | Complete | `tests/tui` | Complete | Live dashboard, non-TTY guard, token handshake |
| Presets | Complete | `benchmarks/tests/presets.rs` | Complete | Edge, cache, etcd sidecar, production |
| Observability | Complete | `tests/transports/http_metrics.rs`, `tests/tui` | Complete | Counters, per-scope stats, Prometheus, p99 |
| Container image | Complete | `.github/workflows/docker.yml` | Complete | Distroless, nonroot, multi-arch |

## 3. Release Bundle Matrix

Each binary archive contains `storkvd`, `storkvctl`, `storkv-top`, `README.md`, `LICENSE`, `CHANGELOG.md`, `scripts/install.sh`, `scripts/install.ps1`, and `presets/`. Each FFI archive contains the shared and static libraries, the C and C++ headers, the C, C++, Python, Java, and TypeScript binding trees, `README.md`, `LICENSE`, and `CHANGELOG.md`. The Windows x64 job also builds `storkv-0.1.0-x86_64-pc-windows-msvc.msi`. Each FFI target also produces one platform-tagged Python wheel.

| Target triple | Binary archive | FFI archive | Verification |
| :------------ | :------------- | :---------- | :----------- |
| `x86_64-unknown-linux-gnu` | `storkv-0.1.0-x86_64-unknown-linux-gnu.tar.gz` | `storkv-ffi-0.1.0-x86_64-unknown-linux-gnu.tar.gz` | Workflow matrix, publish job archive check |
| `aarch64-unknown-linux-gnu` | `storkv-0.1.0-aarch64-unknown-linux-gnu.tar.gz` | `storkv-ffi-0.1.0-aarch64-unknown-linux-gnu.tar.gz` | Workflow matrix, native ARM runner |
| `x86_64-unknown-linux-musl` | `storkv-0.1.0-x86_64-unknown-linux-musl.tar.gz` | Not built | Workflow matrix, static Linux |
| `x86_64-apple-darwin` | `storkv-0.1.0-x86_64-apple-darwin.tar.gz` | `storkv-ffi-0.1.0-x86_64-apple-darwin.tar.gz` | Workflow matrix, Intel runner |
| `aarch64-apple-darwin` | `storkv-0.1.0-aarch64-apple-darwin.tar.gz` | `storkv-ffi-0.1.0-aarch64-apple-darwin.tar.gz` | Workflow matrix, Apple Silicon runner |
| `x86_64-pc-windows-msvc` | `storkv-0.1.0-x86_64-pc-windows-msvc.zip` | `storkv-ffi-0.1.0-x86_64-pc-windows-msvc.zip` | Workflow matrix, MSVC x64 |
| `aarch64-pc-windows-msvc` | `storkv-0.1.0-aarch64-pc-windows-msvc.zip` | `storkv-ffi-0.1.0-aarch64-pc-windows-msvc.zip` | Workflow matrix, MSVC ARM64 cross build |

The FFI matrix covers Linux (`x86_64`, `aarch64`), macOS (`x86_64`, `aarch64`), and Windows (`x86_64`, `aarch64`). The musl target ships binaries only because the C ABI is built against the platform C runtime.

## 4. Preset and Operator UX Audit

| Check | Result |
| :---- | :----- |
| Preset `embedded-edge.toml` starts | PASS |
| Preset `redis-cache.toml` starts | PASS |
| Preset `etcd-sidecar.toml` starts | PASS |
| Preset `single-node-prod.toml` starts | PASS |
| `storkvd --help` and `--version` | PASS (`storkvd 0.1.0`) |
| `storkvctl --help` and `--version` | PASS (`storkvctl 0.1.0`) |
| `storkv-top --help` and `--version` | PASS (`storkv-top 0.1.0`) |
| `storkv-top` with `NO_COLOR=1` on a non-TTY pipe | PASS (clear terminal error) |
| `--strict-admin` without a token prints guidance | PASS |
| `--strict-admin` with `--admin-token` starts quietly | PASS |
| Put, get, and TTL expiry over REST | PASS |
| Prefix scan, `put_if`, and transaction over REST | PASS |
| Automatic backup and offline restore | PASS (7 generations, sequence 6) |
| Restored tree passes `storkvctl doctor` and serves data | PASS |
| Error: port already bound | PASS (exit 1, `AddrInUse`) |
| Error: missing TLS key | PASS (exit 2, clap guidance) |
| Error: invalid TLS PEM | PASS (exit 1) |
| Error: empty admin token | PASS (exit 1) |
| Error: non-empty restore target | PASS (exit 1, `RestoreTargetNotEmpty`) |

The 29-check smoke matrix ran against the debug binaries on Windows. A temporary harness under the system temp directory produced every result above. The harness is not committed.

## 5. Fixed During Launch Pass

- Added `--version` to `storkvd` and `storkvctl`.
- Added a non-TTY guard to `storkv-top` so a pipe fails with guidance instead of entering raw mode.
- Added a startup warning when `--strict-admin` has no token and no admin listener.
- Fixed point reads and key metadata lookups that hid every key in an `SSTable` when one key in the same file had an expired TTL. The read path now filters expired records per key. A regression test covers the mixed file.
- Added complete crate metadata to every publishable crate.
- Added `CHANGELOG.md` and the release workflow.
- Documented `storkvs://` in the README and the non-TTY behavior in the `storkv-top` reference.
- Corrected the FIFO retention warning so it matches the implementation: a file is dropped when its newest expiry passes.

## 6. Final Verification Gate

| Command | Scope | Exit |
| :------ | :---- | ---: |
| `cargo audit --deny warnings` | Dependency advisories | 0 |
| `cargo deny check` | License, ban, and source policy | 0 |
| `cargo metadata --locked --format-version 1 > /dev/null` | Lockfile freshness | 0 |
| `cargo fmt --all -- --check` | Formatting | 0 |
| `cargo xtask check-layout` | File size, module, panic, and marker rules | 0 |
| `cargo xtask docs-lint` | Public Markdown, links, and drift | 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | Compiler lints | 0 |
| `cargo xtask verify-headers` | C header matches cbindgen output | 0 |
| `cargo test --workspace` | Rust workspace tests | 0 |
| `cargo xtask test bindings --with-server` | C, C++, Python, Java, and TypeScript bindings | 0 (C++ skipped on this host: no `g++` or `cl`) |
| `npm audit` in `bindings/ts` | TypeScript dependencies | 0 |
| `cargo package -p storkv-proto --list --allow-dirty` | Crate tarball contents | 0 |
| `cargo package -p storkv --list --allow-dirty` | Umbrella crate tarball contents | 0 |

## 7. Distribution Surface

| Surface | Artifact | Entry point |
| :------ | :------- | :---------- |
| crates.io | `storkv-proto`, `storkv-core`, `storkv-client`, `storkv-server`, `storkv-sdk`, `storkv-cli`, `storkv-tui`, `storkv-ffi`, `storkv` | `cargo xtask publish-crates` |
| GitHub Releases | Binary archives, FFI archives, MSI, `SHA256SUMS.txt` | Tag push `v0.1.0` |
| PyPI | Six platform wheels plus sdist | `publish-pypi` job |
| npm | Six native prebuilds in `prebuilds/<platform>-<arch>/` | `publish-npm` job |
| Maven | `dev.m4tt3o:storkv:0.1.0` with `META-INF/native/` | `publish-maven` job |
| GitHub Pages | `https://storkv.m4tt3o.dev`, hosted `install.sh` and `install.ps1` | `docs.yml` deploy job |

The release workflow publishes nothing when `dry_run` is `true`. Each downstream job also requires its registry secret. The working tree does not run a live publish.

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
