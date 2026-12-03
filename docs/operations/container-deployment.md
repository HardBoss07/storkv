<p align="left">
  <img alt="StorKV" src="../../assets/logo.svg" width="44" height="44" />
</p>

# Container deployment

The repository ships a multi-stage `Dockerfile`, a `docker-compose.yml`, and the `storkv.example.toml` reference file. The image builds `storkvd` and `storkvctl` in release mode and runs them on a distroless base.

## Image stages

The build stage uses `rust:1.100-slim-trixie`, which matches the Debian 13 runtime. It installs `build-essential` and `pkg-config`, copies the workspace, and runs `cargo build --release --locked` for `storkv-server` and `storkv-cli`.

The runtime stage uses `gcr.io/distroless/cc-debian13:nonroot`. It contains these paths:

| Path                       | Owner         | Content                 |
| :------------------------- | :------------ | :---------------------- |
| `/usr/local/bin/storkvd`   | `65532:65532` | Server binary           |
| `/usr/local/bin/storkvctl` | `65532:65532` | Operator CLI            |
| `/var/lib/storkv`          | `65532:65532` | Database directory      |
| `/var/lib/storkv/backups`  | `65532:65532` | Backup directory        |
| `/etc/storkv`              | `65532:65532` | Configuration directory |

The image runs as UID and GID `65532`. The runtime has no shell. Mount persistent volumes on `/var/lib/storkv` and make them writable by `65532`.

The image entry point is `storkvd`. The default command sets `--data-dir /var/lib/storkv` and `--listen 0.0.0.0:7878`.

## Ports and health check

The image exposes these ports:

| Port    | Transport    |
| :------ | :----------- |
| `7878`  | Native TCP   |
| `7879`  | Native admin |
| `8080`  | HTTP REST    |
| `8081`  | WebSocket    |
| `9090`  | gRPC         |
| `6379`  | Redis RESP   |
| `11211` | Memcached    |

The `HEALTHCHECK` runs `storkvctl health --sock 127.0.0.1:7878` in exec form. It needs no shell. The check uses a 30 second interval, a 5 second timeout, a 15 second start period, and 3 retries.

## Build and run one container

```bash
docker build -t storkv .
docker run --rm -p 7878:7878 -v storkv-data:/var/lib/storkv storkv
```

Pass a config file when you need non-default settings:

```bash
docker run --rm \
  -p 7878:7878 \
  -v storkv-data:/var/lib/storkv \
  -v "$PWD/storkv.toml:/etc/storkv/storkv.toml:ro" \
  storkv --config /etc/storkv/storkv.toml
```

## Compose stack

Copy the example file first, then set `STORKV_CONFIG` to the copied path:

```bash
cp storkv.example.toml storkv.toml
STORKV_CONFIG=./storkv.toml \
STORKV_ADMIN_TOKEN="$(openssl rand -hex 32)" \
STORKV_REDIS_PASSWORD="$(openssl rand -hex 32)" \
docker compose up -d
```

The compose file mounts the configuration read-only at `/etc/storkv/storkv.toml` and keeps `/var/lib/storkv` in the `storkv-data` named volume. It maps the native, HTTP, WebSocket, gRPC, Redis, and Memcached ports. It sets the `STORKV_*` variables for the listen addresses, the role, the admin token, the Redis password, and backup settings.

When `STORKV_CONFIG` is unset, the compose file mounts `storkv.example.toml`. The environment values then define the runtime.

> [!WARNING]
> The compose defaults `STORKV_ADMIN_TOKEN` and `STORKV_REDIS_PASSWORD` to `change-me-in-production`. Replace both values before you expose any listener.

## Replica profile

Start the primary and the replica together:

```bash
docker compose --profile replica up -d
```

The replica reads from `storkv://storkv:7878`, stores its data in the `storkv-replica-data` volume, and publishes the native listener on host port `7978` and the HTTP listener on host port `8180`. Read [Replication](replication.md) for the roles.

## Image tags

The `.github/workflows/docker.yml` workflow builds the image on pull requests and pushes a multi-arch image to `ghcr.io/hardboss07/storkv` on a `v*` tag. It builds `linux/amd64` and `linux/arm64`.

| Tag          | Source                  |
| :----------- | :---------------------- |
| `latest`     | Newest `v*` tag         |
| `1.2.3`      | Full semantic version   |
| `1.2`        | Major and minor version |
| `sha-<hash>` | Commit hash             |

Pull the latest image:

```bash
docker pull ghcr.io/hardboss07/storkv:latest
```

Refresh an existing deployment:

```bash
docker compose pull
docker compose up -d
```

## Related guides

- [Configuration](configuration.md)
- [Replication](replication.md)
- [TLS and authentication](tls-and-authentication.md)
- [Backup and restore](backup-and-restore.md)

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
