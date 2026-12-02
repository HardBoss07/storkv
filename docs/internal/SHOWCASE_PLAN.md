# StorKV Showcase Plan

## Session Handoff
- Completed: Milestone 1
- In Progress: none
- Next Milestone: 2
- Notes: `cargo xtask demo` runs the build, server guard, readiness wait, and the five-protocol workload. Headless run passed. Layout, check, and clippy passed.
- Updated: 2026-12-02

## 1. Verified CLI and Config Contract

### `storkvd`
Source: `crates/storkv-server/src/bin/storkvd/args.rs`, `main.rs`, `startup.rs`.

| Flag | Env var | Default |
| --- | --- | --- |
| `--config PATH` | `STORKV_CONFIG` | none |
| `--data-dir PATH` | `STORKV_DATA_DIR` | `./data/storkv` |
| `--listen ADDR` | `STORKV_LISTEN` | `127.0.0.1:7878` |
| `--admin-sock ADDR` | `STORKV_ADMIN_SOCK` | none |
| `--http-listen ADDR` | `STORKV_HTTP_LISTEN` | none |
| `--ws-listen ADDR` | `STORKV_WS_LISTEN` | none |
| `--grpc-listen ADDR` | `STORKV_GRPC_LISTEN` | none |
| `--redis-listen ADDR` | `STORKV_REDIS_LISTEN` | none |
| `--memcached-listen ADDR` | `STORKV_MEMCACHED_LISTEN` | none |
| `--admin-token TOKEN` | `STORKV_ADMIN_TOKEN` | none |
| `--admin-token-file PATH` | `STORKV_ADMIN_TOKEN_FILE` | none |
| `--redis-password VALUE` | `STORKV_REDIS_PASSWORD` | falls back to admin token |
| `--strict-admin` | `STORKV_STRICT_ADMIN` | false |
| `--http-admin` | `STORKV_HTTP_ADMIN` | false |
| `--ws-admin` | `STORKV_WS_ADMIN` | false |
| `--grpc-admin` | `STORKV_GRPC_ADMIN` | false |

`--admin-token` and `--admin-token-file` are mutually exclusive. Listen addresses
are validated before every listener binds. A bind failure stops startup.

### TOML keys
Source: `storkv.example.toml`, `crates/storkv-server/src/config/file.rs`.

Exact keys: `data_dir`, `listen`, `admin_sock`, `http_listen`, `ws_listen`,
`grpc_listen`, `redis_listen`, `memcached_listen`, `role`, `primary_uri`,
`admin_token`, `admin_token_file`, `redis_password`, `strict_admin`,
`http_admin`, `ws_admin`, `grpc_admin`, `backup_dir`, `backup_pipe_cmd`,
`backup_pipe_args`, `backup_compression`, `backup_interval_secs`,
`backup_retention`, `backup_ship_wal`, `tls_cert`, `tls_key`, `[[scopes]]`.
Unknown keys are rejected. Command line values override environment values,
and both override file values.

There is no `etcd_listen` key and no etcd listener flag. The etcd v3 gateway is
served by the HTTP listener on `/v3/kv/*` and `/v3/lease/*`
(`crates/storkv-server/src/transports/http.rs`). `/metrics` is also on the HTTP
listener.

### Ports
The existing `sandbox` mapping is `native = base`, `http = base + 1`,
`ws = base + 2`, `grpc = base + 3`, `redis = base + 4`,
`memcached = base + 5`, with base `7878`. Reuse this mapping for `demo`.

### `storkvctl`
Source: `crates/storkv-cli/src/bin/storkvctl/cli.rs`.

Subcommands and flags:
- `health --sock ADDR` (default `127.0.0.1:7878`)
- `doctor --data-dir PATH` (default `./data/storkv`)
- `backup --sock ADDR --out PATH`
- `backup-status --sock ADDR`
- `backup-verify --sock ADDR --target-seq N`
- `compact --sock ADDR --scope NAME --start TEXT --end TEXT`
- `restore --backup-dir PATH --out-dir PATH --target-seq N`
- `migrate --sock URI --data-dir PATH --export-jsonl PATH --import-jsonl PATH`
  `--scope NAME --into-scope NAME --from-redis URI`
- `ycsb --sock ADDR --workload NAME --records N --ops N`
  (defaults: workload `a`, records `100`, ops `100`)

### `storkv-top`
Source: `crates/storkv-tui/src/args.rs`.

Flags: `--interval-ms N` (default `1000`), `--sock ADDR` (default
`127.0.0.1:7878`), `--admin-token TOKEN` (env `STORKV_ADMIN_TOKEN`).

### `xtask`
Source: `xtask/Cargo.toml`, `cli.rs`, `lib.rs`, `main.rs`.

Dependencies: `ctrlc`, `grep-matcher`, `grep-regex`, `grep-searcher`, `ignore`,
`rcgen`. Add no new dependency. `cli::parse` returns `Action`; `main.rs` matches
every action. Existing helpers: `tools::reset_dir`, `test_runner::cargo`
(crate visible), `metadata::workspace_root`.

## 2. File and Line-Budget Map

Rust files must stay at or below 250 lines. Never add `mod.rs`.

| File | Action | Budget |
| --- | --- | --- |
| `xtask/src/demo.rs` | create | 150 |
| `xtask/src/demo/workload.rs` | create | 130 |
| `xtask/src/cli.rs` | edit | 225 total |
| `xtask/src/lib.rs` | edit | 20 total |
| `xtask/src/main.rs` | edit | 70 total |
| `xtask/tests/demo.rs` | create | 120 |
| `showcase/storkv.showcase.toml` | create | 30 |
| `showcase/Dockerfile` | create | 60 |
| `showcase/run-showcase.sh` | create | 80 |
| `showcase/README.md` | create | 100 |
| `README.md` | edit | one link line |
| `docs/internal/SHOWCASE_PLAN.md` | delete in Milestone 3 | n/a |

`demo.rs` holds `DemoOptions`, `parse_options`, `run`, the RAII guard, `storkvd`
spawn, readiness wait, and `storkv-top` handoff. `demo/workload.rs` holds the
raw stdlib protocol clients and the `storkvctl ycsb` child. No new dependencies.

## 3. Three Atomic Milestones

### Milestone 1: `cargo xtask demo`
1. Add `Action::Demo(DemoOptions)` to `cli.rs`; dispatch `demo::parse_options`
   for the `demo` command. Add `pub mod demo;` to `lib.rs` and dispatch in
   `main.rs`.
2. Flags: `--headless`, `--duration-secs N` (default `30`), `--port N`
   (default `7878`). Reject `--port` above `65530` and `--duration-secs 0` with
   `XtaskError::InvalidArgument`. Headless mode requires a positive duration.
3. Build `storkvd`, `storkvctl`, and `storkv-top` with `test_runner::cargo`.
   Resolve `target/debug` names, with `.exe` on Windows.
4. Create `target/demo/demo-<pid>`, reset it, and spawn `storkvd` with
   `--data-dir`, the six listen flags, no admin token, and inherited stdio.
5. RAII guard: kill and wait for both children, then remove the temp directory
   on drop. Cover Ctrl+C and early errors.
6. Wait for readiness by dialing the native port with a short retry loop and a
   bounded timeout.
7. Run the workload in order: native `storkvctl ycsb`, HTTP PUT and GET, etcd
   `/v3/kv/put` and `/v3/kv/range`, Redis RESP SET and GET, Memcached ASCII set
   and get. Print one line per protocol. Use raw `std::net::TcpStream`; no
   client crate.
8. Headless: stop after the remaining duration, then clean up. Foreground: spawn
   `storkv-top --sock 127.0.0.1:<port>` with inherited stdio, wait for it, then
   clean up.
9. Verify with `cargo xtask check-layout`, `cargo check -p xtask --tests`, and
   `cargo clippy -p xtask --tests -- -D warnings`.

### Milestone 2: Tests
1. `xtask/tests/demo.rs` uses the standard integration-test allow block from
   `xtask/tests/hygiene.rs`.
2. Parse tests through `xtask::cli::parse`: accept `demo --headless
   --duration-secs 3 --port 7990`; reject a non-numeric or zero duration and an
   out-of-range port.
3. One headless smoke test runs `env!("CARGO_BIN_EXE_xtask")` with
   `demo --headless --duration-secs 1 --port <free port>`. Pick the port by
   binding `127.0.0.1:0`, read it, then release it. Assert success.
4. Verify with `cargo test -p xtask` and
   `cargo xtask demo --headless --duration-secs 3`.

### Milestone 3: Showcase
1. `showcase/storkv.showcase.toml`: exact keys only. Native `0.0.0.0:7878`,
   HTTP `0.0.0.0:8080`, Redis `0.0.0.0:6379`, Memcached `0.0.0.0:11211`,
   `data_dir = "/data"`, optional `[[scopes]]` named `showcase`. No etcd key.
2. `showcase/Dockerfile`: multi-stage build from `rust:1.100-slim-trixie`,
   copy the workspace, build `storkv-server`, `storkv-cli`, and `storkv-tui`,
   then use `gcr.io/distroless/cc-debian13:nonroot`. Copy `storkvd`,
   `storkvctl`, `storkv-top`, and the showcase TOML. Expose `7878 8080 6379
   11211`. Entrypoint `storkvd --config /etc/storkv/storkv.showcase.toml`.
3. `showcase/run-showcase.sh`: start the container, wait for `storkvctl health`,
   then open a `tmux` window split into server logs, `storkv-top`, and a
   protocol demo pane (`redis-cli`, `nc` for Memcached, `curl` for HTTP and
   etcd). Check for `tmux` and `docker` and print a clear error if missing.
4. `showcase/README.md`: one-screen instructions for `docker build`, the script,
   ports, and the etcd-on-HTTP note.
5. Add one line in the root `README.md` Quickstart that links to
   `showcase/README.md`.
6. Verify with `cargo xtask docs-lint`. The lint scans `README.md`, `SPEC.md`,
   `FORMAT.md`, and public `docs/`; it does not scan `showcase/README.md`, so
   keep that file short and STE-clean by review.
7. Delete `docs/internal/SHOWCASE_PLAN.md` only after all checks pass.

## Constraints for Every Session
- No em dash or en dash in any new text.
- Rustdoc and comments follow ASD-STE100. Markdown follows it at 80 percent or
  better.
- No `#[cfg(test)]` in `src/`. Tests live in `xtask/tests/demo.rs`.
- No `.unwrap()`, `.expect()`, or `panic!()` in xtask `src/`.
- No new crate dependency.
