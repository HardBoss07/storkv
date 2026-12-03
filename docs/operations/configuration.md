<p align="left">
  <img alt="StorKV" src="../../assets/logo.svg" width="44" height="44" />
</p>

# Configuration

You set every `storkvd` option with a command-line flag, an environment variable, a TOML file, or the built-in default. The embedded engine takes a Rust value.

## Daemon flags

`storkvd` accepts these flags:

| Flag                     | Default          | Purpose                                                 |
| :----------------------- | :--------------- | :------------------------------------------------------ |
| `--config`               | none             | Load settings from a TOML file                          |
| `--no-banner`            | off              | Do not print the startup banner                         |
| `--data-dir`             | `./data/storkv`  | Directory that holds the database                       |
| `--listen`               | `127.0.0.1:7878` | Native TCP listener                                     |
| `--tls-cert`             | none             | PEM certificate for the native TLS listener             |
| `--tls-key`              | none             | PEM private key for the native TLS listener             |
| `--admin-sock`           | none             | Native admin listener; accepts TCP or a Unix path       |
| `--http-listen`          | none             | HTTP REST and binary RPC listener                       |
| `--ws-listen`            | none             | WebSocket listener                                      |
| `--grpc-listen`          | none             | gRPC listener                                           |
| `--redis-listen`         | none             | Redis RESP listener                                     |
| `--redis-password`       | none             | Password for the Redis RESP listener                    |
| `--memcached-listen`     | none             | Memcached ASCII listener                                |
| `--strict-admin`         | off              | Restrict admin-only requests                            |
| `--admin-token`          | none             | Shared admin secret for auxiliary transports            |
| `--admin-token-file`     | none             | Read the admin secret from this file                    |
| `--http-admin`           | off              | Treat every HTTP connection as admin                    |
| `--ws-admin`             | off              | Treat every WebSocket connection as admin               |
| `--grpc-admin`           | off              | Treat every gRPC connection as admin                    |
| `--backup-dir`           | none             | Enable autonomous backup into this directory            |
| `--backup-interval-secs` | 3600             | Seconds between full backups                            |
| `--backup-retention`     | 7                | Number of full generations to keep                      |
| `--backup-ship-wal`      | off              | Ship sealed WAL segments between full backups           |
| `--backup-pipe-cmd`      | none             | Send backup archives to a child process                 |
| `--backup-pipe-arg`      | none             | Repeatable argument for the pipe command                |
| `--backup-compression`   | `none`           | Archive compression: `none`, `zstd`, or `lz4`           |
| `--role`                 | `standalone`     | Replication role: `standalone`, `primary`, or `replica` |
| `--primary-uri`          | none             | Primary URI that a replica streams from                 |

Run `storkvd --help` to see the same list from the binary.

## Configuration sources and precedence

`storkvd` reads settings from four sources. From highest to lowest precedence:

1. Command-line flags.
2. `STORKV_*` environment variables.
3. A `storkv.toml` file.
4. Built-in defaults.

Each flag has one environment variable. To build the name, upper-case the long flag name, replace every `-` with `_`, and add the `STORKV_` prefix. For example, `--http-listen` reads `STORKV_HTTP_LISTEN`, `--data-dir` reads `STORKV_DATA_DIR`, and `--config` reads `STORKV_CONFIG`. For the repeatable `--backup-pipe-arg` flag, set `STORKV_BACKUP_PIPE_ARGS` to a comma-separated list.

Boolean flags accept `true`, `false`, `1`, and `0` in their environment variables. A value of `false` or `0` overrides a `true` value from the file. For example, `STORKV_STRICT_ADMIN=false` disables `strict_admin = true` in the file.

A strict-admin server with no admin token and no admin listener rejects every admin-only request. It prints a startup warning in that case.

`storkvd` loads a configuration file only when you pass `--config` or set `STORKV_CONFIG`. It does not search the current working directory for `storkv.toml`. When you set both, `--config` wins over `STORKV_CONFIG`.

The repository root contains `storkv.example.toml`. It is a complete commented template for every supported key. Copy it, then remove the leading `# ` from the settings that you need.

The TOML file accepts these top-level keys:

```toml
data_dir = "./data/storkv"
listen = "127.0.0.1:7878"
admin_sock = "127.0.0.1:7879"
http_listen = "127.0.0.1:8080"
ws_listen = "127.0.0.1:8081"
grpc_listen = "127.0.0.1:9090"
redis_listen = "127.0.0.1:6379"
memcached_listen = "127.0.0.1:11211"
role = "standalone"
primary_uri = "storkv://127.0.0.1:7878"
admin_token = "change-me"
admin_token_file = "/etc/storkv/admin.token"
redis_password = "change-me"
strict_admin = false
http_admin = false
ws_admin = false
grpc_admin = false
backup_dir = "./backups"
backup_pipe_cmd = "/usr/local/bin/upload-backup"
backup_pipe_args = ["--bucket", "prod-storkv"]
backup_compression = "none"
backup_interval_secs = 3600
backup_retention = 7
backup_ship_wal = false
tls_cert = "/etc/storkv/server.crt"
tls_key = "/etc/storkv/server.key"

[[scopes]]
name = "sessions"
durability = "strict_fsync"
retention = "ttl"
default_ttl_ms = 3600000
min_ttl_ms = 1000
max_ttl_ms = 86400000
allow_permanent = false
active_ttl_tracking = true
storage_mode = "disk"
prefix_bloom_len = 1024
```

Pass a file with `--config` or `STORKV_CONFIG`:

```toml
data_dir = "/var/lib/storkv"
listen = "0.0.0.0:7878"
http_listen = "0.0.0.0:8080"
role = "primary"
strict_admin = true
```

```bash
./target/release/storkvd --config /etc/storkv/storkv.toml
```

Use snake_case keys. The file accepts the same settings as the flags. A setting that the file does not contain keeps its environment value or built-in default.

Startup stops with an error in these cases:

- The file cannot be read.
- The file has invalid TOML.
- The file has an unknown key.
- A final listen address is empty or has an invalid format.

The server validates the final values after the merge. A lower-precedence invalid value does not stop startup when a higher-precedence source replaces it.

## Start with a minimal set

```bash
./target/release/storkvd --data-dir ./data/storkv
```

This command starts only the native listener on `127.0.0.1:7878`. No admin listener and no compatibility listener start. The server creates the `default` scope on first open.

## Provision scopes from the file

Add one `[[scopes]]` table for each scope that the server must create at startup. The server creates or verifies every declared scope before it opens the listeners. An existing scope keeps all of its keys and receives the declared TTL guardrails. Startup fails when an entry is invalid or the file declares a name more than once.

On a daemon restart, the server keeps existing scope data. It also applies the declared `min_ttl_ms`, `max_ttl_ms`, `allow_permanent`, and `active_ttl_tracking` values again, so the guardrails stay enforced. The manifest does not store these guardrails. The configuration file is the source of truth for them.

```toml
[[scopes]]
name = "sessions"
durability = "strict_fsync"
retention = "ttl"
default_ttl_ms = 3600000
min_ttl_ms = 1000
max_ttl_ms = 86400000
allow_permanent = false
active_ttl_tracking = true
storage_mode = "disk"
prefix_bloom_len = 1024
```

| Key                   | Default        | Purpose                                                 |
| :-------------------- | :------------- | :------------------------------------------------------ |
| `name`                | none           | Unique scope name. Required.                            |
| `durability`          | `strict_fsync` | `strict_fsync` or `buffered`.                           |
| `retention`           | `permanent`    | `permanent` or `ttl`.                                   |
| `default_ttl_ms`      | none           | Default lifetime for a `ttl` scope. Required for `ttl`. |
| `min_ttl_ms`          | none           | Minimum allowed lifetime.                               |
| `max_ttl_ms`          | none           | Maximum allowed lifetime.                               |
| `allow_permanent`     | `true`         | Permit writes without an expiry.                        |
| `active_ttl_tracking` | `false`        | Emit expiry events from a background tracker.           |
| `storage_mode`        | `disk`         | `disk`, `in_memory`, or `in_memory_persistent`.         |
| `prefix_bloom_len`    | none           | Prefix Bloom filter size in bytes.                      |

A `ttl` scope requires a positive `default_ttl_ms`. The default lifetime must stay between `min_ttl_ms` and `max_ttl_ms` when those limits are set. A `permanent` scope must not set `default_ttl_ms`.

The `min_ttl_ms`, `max_ttl_ms`, and `prefix_bloom_len` values must be greater than zero.

The default `retention` is `permanent`. If you combine `retention = "permanent"` with `allow_permanent = false`, then every write in that scope must set an explicit per-key TTL. The TTL must fall between `min_ttl_ms` and `max_ttl_ms` when those limits are set. A write without a TTL fails with a client error.

## Add a dedicated admin listener

```bash
./target/release/storkvd \
  --data-dir ./data/storkv \
  --listen 127.0.0.1:7878 \
  --admin-sock 127.0.0.1:7879 \
  --strict-admin
```

A native connection on `127.0.0.1:7879` can run admin-only requests. A connection on `127.0.0.1:7878` cannot, even if it knows the admin token, because the native listener has no token header.

On Unix, use a socket path:

```bash
./target/release/storkvd \
  --data-dir /var/lib/storkv \
  --admin-sock unix:///run/storkv-admin.sock \
  --strict-admin
```

The server removes an existing socket file at the path before the bind.

On Unix, `storkvd` sets the socket directory mode to `0700` and the socket file mode to `0600`. Only the server user can connect. Startup fails when the server cannot apply these modes.

## Enable TLS on the native listener

The native TCP listener supports built-in TLS. Pass both the certificate and the key:

```bash
./target/release/storkvd \
  --data-dir ./data/storkv \
  --listen 127.0.0.1:7878 \
  --tls-cert /etc/storkv/server.crt \
  --tls-key /etc/storkv/server.key
```

Both files use PEM format. You must pass both flags together. Startup fails when only one flag is set or when the server cannot read a file. The server also checks that the certificate and key form a valid server identity.

A Rust client connects to this listener with `storkvs://host:port`. The client trusts the system roots by default and uses the bundled `webpki-roots` bundle when the system store is empty. Set `STORKV_CA_FILE` to a PEM file to trust a private or self-signed CA:

```bash
STORKV_CA_FILE=/etc/storkv/ca.pem ./target/release/storkvctl health --sock storkvs://127.0.0.1:7878
```

TLS applies to the native TCP listener only. The HTTP, WebSocket, gRPC, Redis, and Memcached listeners stay plaintext. Put a TLS proxy in front of those listeners when you need encrypted access. Read [TLS and authentication](tls-and-authentication.md) for the trust rules, the token rules, and the scope guardrails.

## Protect auxiliary transports

```bash
./target/release/storkvd \
  --data-dir ./data/storkv \
  --http-listen 127.0.0.1:8080 \
  --grpc-listen 127.0.0.1:9090 \
  --strict-admin \
  --admin-token-file /etc/storkv/admin.token
```

The token file must hold one line. Use `--admin-token-file` or set `STORKV_ADMIN_TOKEN`. Do not pass the token on the command line. Process arguments are visible to other users.

A client presents the token in a request header:

```bash
curl -sS -X POST http://127.0.0.1:8080/v1/admin/compact \
  -H "x-storkv-admin-token: $STORKV_ADMIN_TOKEN"
```

Or as a bearer token:

```bash
curl -sS -X POST http://127.0.0.1:8080/v1/admin/compact \
  -H "authorization: Bearer $STORKV_ADMIN_TOKEN"
```

A gRPC client sends the token as metadata. The exact metadata key depends on your generated client.

Use `--http-admin` when the HTTP listener sits on a private network and every caller is trusted:

```bash
./target/release/storkvd \
  --data-dir ./data/storkv \
  --http-listen 127.0.0.1:8080 \
  --http-admin \
  --strict-admin
```

The same pattern applies to `--ws-admin` and `--grpc-admin`.

## Protect the Redis listener

Pass `--redis-password` or set `STORKV_REDIS_PASSWORD`. When `--redis-password` is absent or empty, the Redis listener uses `--admin-token`. When neither is set, Redis connections start authenticated. Startup rejects an empty inline `--admin-token`.

```bash
./target/release/storkvd \
  --data-dir ./data/storkv \
  --redis-listen 127.0.0.1:6379 \
  --redis-password "$STORKV_REDIS_PASSWORD"
```

A Redis client must run `AUTH` before it uses other commands. `AUTH`, `HELLO`, and `PING` work before authentication. Read [Redis compatibility](../guides/compatibility-redis.md) for the handshake details.

> [!WARNING]
> `--admin-token`, `--admin-token-file`, and `STORKV_ADMIN_TOKEN` protect native admin access through an admin handshake. A native client starts non-admin and must present the token before it sends an admin-only request. `storkv-top --admin-token` and `STORKV_ADMIN_TOKEN` perform this handshake.

## Enable autonomous backup

```bash
./target/release/storkvd \
  --data-dir ./data/storkv \
  --backup-dir ./backups \
  --backup-interval-secs 3600 \
  --backup-retention 7 \
  --backup-ship-wal
```

This command writes a full generation every hour, keeps seven full generations, and ships sealed WAL segments between full backups.

The server prints this line at startup:

```text
storkvd backups enabled at ./backups
```

`--backup-ship-wal` has no effect when `--backup-dir` is absent.

## Send backups to a child process

```bash
./target/release/storkvd \
  --data-dir ./data/storkv \
  --backup-dir ./backups \
  --backup-pipe-cmd /usr/local/bin/upload-backup \
  --backup-pipe-arg --bucket \
  --backup-pipe-arg prod-storkv \
  --backup-compression zstd
```

The command receives the archive on standard input. Repeat `--backup-pipe-arg` for each argument.

`--backup-compression` accepts `none`, `zstd`, or `lz4`. The name is case-insensitive. An unknown value stops startup with an error:

```text
unsupported backup compression `gzip` (expected none, zstd, or lz4)
```

`--backup-compression` applies to the pipe sink. A local backup directory stores files without extra compression.

## Run a primary and a replica

A primary streams committed WAL frames to a replica. A replica rejects writes and serves reads at its consistency level. Read [Replication](replication.md) for the startup commands, the resume cursor, the snapshot fallback, and the limits.

## Run in a container

The repository ships a multi-stage `Dockerfile`, a `docker-compose.yml`, and the `storkv.example.toml` reference file. Read [Container deployment](container-deployment.md) for the image stages, the port map, the volume layout, the health check, the replica profile, and the image tags.

## Embedded options

The embedded engine reads `DbOptions`:

```rust
use std::time::Duration;
use storkv_core::{Db, DbOptions};

let options = DbOptions {
    max_wal_pin_bytes: 128 * 1024 * 1024,
    max_wal_pin_age: Duration::from_secs(120),
    enable_background_compaction: true,
    ..DbOptions::default()
};
let db = Db::open("./data/storkv", options)?;
```

| Field                                 | Type          | Default | Effect                                                        |
| :------------------------------------ | :------------ | :------ | :------------------------------------------------------------ |
| `max_wal_pin_bytes`                   | `usize`       | 64 MiB  | Maximum WAL bytes that an active reader may pin               |
| `max_wal_pin_age`                     | `Duration`    | 60 s    | Maximum time that an active reader may pin the WAL            |
| `enable_background_compaction`        | `bool`        | `false` | Start the autonomous compaction scheduler                     |
| `l0_compaction_trigger`               | `usize`       | 4       | L0 SSTable count that wakes the scheduler                     |
| `max_background_compactions`          | `usize`       | 2       | Maximum concurrent background compactions                     |
| `compaction_rate_limit_bytes_per_sec` | `Option<u64>` | `None`  | Write rate limit during compaction; `None` is no limit        |
| `block_cache_bytes`                   | `usize`       | 64 MiB  | Shared SSTable block cache budget                             |
| `max_total_wal_bytes`                 | `u64`         | 256 MiB | Maximum unflushed WAL bytes; `0` disables the watermark       |
| `l0_slowdown_writes_trigger`          | `usize`       | 8       | L0 count that starts progressive write slowdown; `0` disables |
| `l0_stop_writes_trigger`              | `usize`       | 12      | L0 count that stops foreground writes; `0` disables           |

The daemon always uses the default `DbOptions`. Read [Compaction and tuning](compaction-and-tuning.md) for the trigger values.

## Tuning flags that do not exist

StorKV has no command line flags for these values:

- WAL segment size. The fixed value is 32 MiB.
- WAL seal interval. The fixed value is 300 seconds.
- Sync interval for the default scope. It uses strict durability.

To change these values, change the source and rebuild.

The database options do control these values:

- `l0_compaction_trigger` sets the L0 count that makes a scope due for compaction. The default is 4.
- `enable_background_compaction` starts the background scheduler. The default is `false`.
- `compaction_rate_limit_bytes_per_sec` paces background SSTable writes. The default is no limit.
- `block_cache_bytes` sets the shared block cache budget. The default is 64 MiB.
- `max_total_wal_bytes`, `l0_slowdown_writes_trigger`, and `l0_stop_writes_trigger` set the write backpressure limits. The defaults are 256 MiB, 8, and 12.

Set these fields in `DbOptions` when you open the database.

## Dashboard flags

`storkv-top` accepts three flags:

| Flag            | Default              | Purpose                                  |
| :-------------- | :------------------- | :--------------------------------------- |
| `--sock`        | `127.0.0.1:7878`     | Server address                           |
| `--interval-ms` | 1000                 | Poll interval in milliseconds            |
| `--admin-token` | `STORKV_ADMIN_TOKEN` | Shared admin token for the connection    |

## CLI environment

`storkvctl` reads no configuration flags from the environment, except that the TLS client reads `STORKV_CA_FILE` to trust a private or self-signed CA.

## Related guides

- [Transports](../guides/transports.md)
- [Backup and restore](backup-and-restore.md)
- [Compaction and tuning](compaction-and-tuning.md)
- [Observability](observability.md)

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
