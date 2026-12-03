<p align="left">
  <img alt="StorKV" src="../../assets/logo.svg" width="44" height="44" />
</p>

# Documentation Plan

This plan records a read-only audit of `README.md` and `docs/` against the current code.
It covers `crates/`, `bindings/`, `proto/`, `storkv.example.toml`, `Dockerfile`, and `docker-compose.yml`.
The audit found no broken relative Markdown links.
The main defects are stale claims, missing route entries, and missing guides for existing features.

Priority meanings:

- P0: the page states something that the code contradicts.
- P1: a core user feature has no complete guide.
- P2: an operational or reference surface lacks a dedicated page.

## P0: Incorrect or drifted docs

### [x] P0-1: README states that StorKV has no background compaction

- Target: `README.md` line 146.
- Sources: `crates/storkv-core/src/options.rs` (`enable_background_compaction`, `l0_compaction_trigger`, `max_background_compactions`), `crates/storkv-core/src/db_ops/maintenance.rs` (`start_compaction_scheduler`), `crates/storkv-core/src/compaction.rs`.
- Problem: the README says StorKV does not start a background compaction thread in v1. The engine has a scheduler, and `docs/concepts/architecture.md` already documents it.
- Change: replace the sentence with the correct default. Background compaction is off by default. A caller enables it with `DbOptions::enable_background_compaction`.
- Also link to `docs/operations/compaction-and-tuning.md`.
- Scope: small, about 3 lines in one file.

### [x] P0-2: README states that the repository has no license

- Target: `README.md` line 433.
- Sources: `LICENSE` (GNU AGPL version 3), `Cargo.toml` line 18 (`license = "AGPL-3.0"`).
- Problem: the README tells readers to treat the code as private. The repository ships the AGPL-3.0 license file.
- Change: replace the section with the AGPL-3.0 statement and a link to `LICENSE`.
- Scope: small, about 3 lines.

### [x] P0-3: Rust minimum version is inconsistent

- Targets: `docs/getting-started/quickstart.md` line 11, `docs/storkv-sdk/index.md` line 46.
- Sources: `Cargo.toml` line 20 (`rust-version = "1.100.0"`), `rust-toolchain.toml` (`channel = "1.100.0"`).
- Problem: both pages say Rust 1.87. `README.md` correctly says 1.100.
- Change: state Rust 1.100.0 in both pages. Add one sentence that the workspace pins the toolchain.
- Scope: small, 2 files and 2 lines.

### [x] P0-4: HTTP reference omits live routes and denies `put_if`

- Target: `docs/reference/http-and-rpc-api.md`.
- Sources: `crates/storkv-server/src/transports/http.rs` lines 58 to 107, `crates/storkv-server/src/transports/http/rest_data/meta.rs`, `crates/storkv-server/src/transports/http/rest_data/key.rs`.
- Problem: the route summary omits these live routes:
  - `GET /v1/scopes/{scope}/meta/{key}`
  - `POST /v1/scopes/{scope}/put-if/{key}`
  - `POST /v1/scopes/{scope}/touch/{key}`
- The conditional write section at line 245 says the REST API has no put-if route. The route exists.
- Change: add the three routes to the summary. Replace the false sentence. Add a `put_if` request example with `condition.kind`, `value_b64`, and optional `ttl_ms`. Add a key metadata example and a touch example. Document the `invalid_query` code for a non-positive `ttl_ms`.
- Scope: medium, about 60 lines in one file.

### [x] P0-5: HTTP merge and TTL behavior are incomplete or wrong

- Target: `docs/reference/http-and-rpc-api.md` lines 224 to 286.
- Sources: `crates/storkv-server/src/transports/http/rest_data/key.rs` (merge parser), `crates/storkv-proto/src/request/types/merge_ops.rs`.
- Problems:
  - The page says `ttl_ms` of 0 or an invalid value means no TTL. The handler returns `400 invalid_query` for both cases.
  - The merge table lists only `counter` and `custom`. The handler also accepts `append`, `max`, `max_i64`, `min`, `min_i64`, `bit_or`, `bit_and`, and the aliases `counter_add` and `add`.
- Change: correct the TTL row. Replace the merge table with every accepted `op`, its field (`delta`, `value`, `bits`, `operand_b64`, `max_len`), and one example for an append and one for a bitwise op. Note that an unknown `op` returns `400 invalid_body`.
- Scope: medium, about 30 lines in one file.

### [x] P0-6: TLS documentation omits the working `storkvs://` client

- Targets: `docs/getting-started/connection-uris.md` lines 73 to 80, `docs/guides/transports.md` line 170, `docs/operations/configuration.md` lines 155 to 169.
- Sources: `crates/storkv-client/src/uri.rs` (`NativeTls`, `storkvs://`), `crates/storkv-client/src/backend/native.rs` (`connect_tls`, `STORKV_CA_FILE`), `crates/storkv-client/src/async_client.rs`.
- Problem: the pages say the Rust client has no TLS option and that only a proxy can encrypt native traffic. The client supports `storkvs://` and reads `STORKV_CA_FILE` for a private CA.
- Change: add `storkvs://host:port` to the URI table. Add the trust rules: system roots by default, `STORKV_CA_FILE` for a private CA. Remove the false proxy-only claim for native TLS. Keep the correct claim that `https://` and `wss://` still use plaintext backends.
- Scope: medium, about 35 lines across 3 files.

### [x] P0-7: Quickstart denies REST key metadata

- Target: `docs/getting-started/quickstart.md` line 161.
- Sources: `crates/storkv-server/src/transports/http.rs` route `/v1/scopes/{scope}/meta/{key}`, `crates/storkv-server/src/transports/http/rest_data/meta.rs` (`key_meta`).
- Problem: the page says the REST data routes do not expose TTL metadata. A metadata route exists.
- Change: replace the sentence with a `curl` example for `/meta/{key}` and the `expires_at_ms` and `seq` fields. Keep the Rust client example.
- Scope: small, about 8 lines.

## P1: Missing core user guides

### [x] P1-1: Conditional writes and merge operators guide

- Target: new `docs/guides/conditional-writes-and-merge.md`.
- Sources: `crates/storkv-core/src/mvcc/operand.rs`, `crates/storkv-core/src/mvcc/operator.rs`, `crates/storkv-core/src/db_ops/put_if.rs`, `crates/storkv-sdk/src/scope/cached/merge.rs`, `crates/storkv-sdk/src/transaction/write.rs`, `crates/storkv-client/src/async_client/put_if.rs`, `crates/storkv-server/src/transports/http/rest_data/meta.rs`, `crates/storkv-ffi/src/scope/put_if.rs`.
- Content: one table for all seven operands with base type, result type, and edge rules. One table for the four `PutCondition` variants. Examples for the SDK, the Rust client, REST, gRPC, and the C ABI. State which bindings support `put_if` and that no FFI merge function exists.
- Link the page from `README.md`, `docs/concepts/mvcc-and-transactions.md`, `docs/reference/http-and-rpc-api.md`, and `docs/storkv-sdk/rust.md`.
- Scope: large, about 120 lines.

### [x] P1-2: Replication operations guide

- Target: new `docs/operations/replication.md`.
- Sources: `crates/storkv-server/src/replication.rs`, `crates/storkv-server/src/server/session.rs`, `crates/storkv-server/src/server/consistency.rs`, `crates/storkv-proto/src/consistency.rs`, `crates/storkv-core/src/db_ops/replication.rs`, `crates/storkv-server/src/config.rs`.
- Content: primary and replica startup, the 100 ms reconnect delay, the resume cursor, the snapshot fallback, per-connection consistency, and the replica default of `Eventual`. Document the read-only behavior of the Redis, Memcached, and etcd front ends. Document the limits: no quorum, no leader election, no automatic failover. Add a two-node example and a `docker compose --profile replica` example.
- Move the replication section out of `docs/operations/configuration.md` and leave a link.
- Scope: large, about 110 lines.

### [x] P1-3: TLS and authentication guide

- Target: new `docs/operations/tls-and-authentication.md`.
- Sources: `crates/storkv-server/src/tls.rs` (`load_acceptor`, `load_mtls_acceptor`, ALPN `b"storkv"`), `crates/storkv-client/src/backend/native.rs`, `crates/storkv-server/src/config/scopes.rs`, `storkv.example.toml`.
- Content: native server TLS with `--tls-cert` and `--tls-key`. The `storkvs://` client URI and `STORKV_CA_FILE`. The admin token header and bearer form. The `--strict-admin`, `--http-admin`, `--ws-admin`, and `--grpc-admin` rules. The Redis password rule.
- State clearly that `load_mtls_acceptor` is a library API only. `storkvd` has no client CA flag, so the daemon cannot enforce mTLS today.
- Add the scope guardrail rules: `min_ttl_ms`, `max_ttl_ms`, `allow_permanent`, and `active_ttl_tracking`.
- Scope: large, about 100 lines.

### [x] P1-4: Binding coverage for conditional writes

- Targets: `docs/storkv-sdk/c.md`, `cpp.md`, `python.md`, `java.md`, `typescript.md`.
- Sources: `crates/storkv-ffi/src/scope/put_if.rs`, `crates/storkv-ffi/src/types/put_if.rs`, `bindings/c/storkv.h`.
- Problem: the C ABI exports `storkv_put_if` and the condition result types. None of the five binding guides mentions it. Each page also implies feature parity with Rust, which is false for merge operators.
- Change: add one short section to each page with the condition kinds and the applied or conflict result. Add a one-line limitation note: merge operators are not exposed through the C ABI.
- Scope: medium, about 15 lines per page.

## P2: Missing operational and reference docs

### [x] P2-1: Native protocol reference

- Target: new `docs/reference/native-protocol.md`.
- Sources: `crates/storkv-proto/src/frame.rs`, `crates/storkv-proto/src/request/types/methods.rs`, `crates/storkv-proto/src/response/types/core.rs`, `SPEC.md`, `FORMAT.md`.
- Content: the `STORKPRT` frame layout, the request method list, the response tags, the 64 MiB frame limit, and one annotated frame example. Link to `SPEC.md` for the full field table.
- Scope: medium, about 80 lines.

### [x] P2-2: gRPC API reference

- Target: new `docs/reference/grpc-api.md`.
- Sources: `proto/storkv/v1/storkv.proto`, `crates/storkv-server/src/transports/grpc/service.rs`, `crates/storkv-server/src/transports/grpc/admin.rs`.
- Content: both services, every RPC, the main message fields, and the error mapping. Include a `grpcurl` example and a note that the listener uses plaintext h2c.
- Scope: medium, about 80 lines.

### [x] P2-3: Container deployment guide

- Target: new `docs/operations/container-deployment.md`.
- Sources: `Dockerfile`, `docker-compose.yml`, `storkv.example.toml`, `.github/workflows/docker.yml`.
- Content: image stages, the distroless nonroot user, writable paths, health check, port map, volume layout, the replica profile, and image tags. Move the container section out of `docs/operations/configuration.md` and leave a link.
- Scope: medium, about 70 lines.

### [x] P2-4: `storkv-top` reference

- Target: new `docs/reference/cli-storkv-top.md`.
- Sources: `crates/storkv-tui/src/bin/storkv-top.rs`, `crates/storkv-tui/src/ui/panels.rs`, `crates/storkv-tui/src/poller.rs`.
- Content: the two flags, the five panels, the refresh behavior, the stale snapshot behavior, and the exit keys. Link it from `docs/operations/observability.md`.
- Scope: small, about 45 lines.

### [x] P2-5: Complete embedded `DbOptions` reference

- Target: `docs/operations/configuration.md` lines 361 to 401.
- Sources: `crates/storkv-core/src/options.rs`.
- Problem: the page lists only `max_wal_pin_bytes` and `max_wal_pin_age` in the table. It omits `enable_background_compaction`, `max_background_compactions`, and several other fields in the prose.
- Change: replace the two-row table with a full field table: type, default, and effect for every `DbOptions` field. Keep the note that `storkvd` uses `DbOptions::default()`.
- Scope: medium, about 30 lines.

### [x] P2-6: README layout and internal index

- Target: `README.md` lines 208 to 244 and lines 198 to 202.
- Sources: repository root.
- Problem: the layout omits `proto/`, `scripts/`, `Dockerfile`, `docker-compose.yml`, `storkv.example.toml`, and `LICENSE`. The internal plan list omits `BENCHMARK_PLAN.md` and `SECURITY_AUDIT.md`.
- Change: add these paths to the tree and add the two internal links.
- Scope: small, about 12 lines.

## Execution order

1. Fix P0 items first. They are short and remove false statements.
2. Write P1-1 and P1-3, because they unblock user questions about merge, `put_if`, TLS, and tokens.
3. Write P1-2, then update the five binding pages in P1-4.
4. Add P2 pages after the P0 and P1 edits pass review.
5. Add cross-links from `README.md` after every new page exists.

## Verification for the documentation work

- Search every edited page for `storkvs://`, `put-if`, `meta`, and `enable_background_compaction` to confirm the new text is consistent.
- Run the relative link check again after the edits.
- Confirm that `cargo xtask test pr` still passes, because `docs/` is inside the workspace.
- Keep rustdoc and Markdown text in ASD-STE100 style, and use no em dashes or en dashes.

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
