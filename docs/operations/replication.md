<p align="left">
  <img alt="StorKV" src="../../assets/logo.svg" width="44" height="44" />
</p>

# Replication

A primary streams committed WAL frames to a replica. A replica applies each frame in order and rejects writes. Replication is asynchronous. This page shows how to start both nodes and how to read from a replica.

Read [Architecture](../concepts/architecture.md) for the write path.

## Start a primary

```bash
./target/release/storkvd \
  --data-dir ./data/primary \
  --listen 127.0.0.1:7878 \
  --role primary
```

A primary serves reads and writes and streams WAL frames to every replica. A standalone node does not serve replication. A replica cannot serve replication, because it rejects a replication start with `NotPrimary`.

## Start a replica

```bash
./target/release/storkvd \
  --data-dir ./data/replica \
  --listen 127.0.0.1:7979 \
  --role replica \
  --primary-uri storkv://127.0.0.1:7878
```

The replica needs the same scopes as the primary. Create the scopes on both nodes, or let the primary snapshot path supply them.

A replica reconnects to the primary after 100 ms when the connection fails or the stream ends. It keeps its last applied sequence number in memory and resumes from that cursor on the next connection.

## Resume cursor and snapshot fallback

The replica sends its last applied sequence number in `ReplicationStart`. The primary replays retained WAL frames from that sequence, then attaches the stream to live commits. The commit lock makes the switch gapless.

A replay reads at most 1024 frames or 16 MiB of payload. When the cursor is older than the retained WAL, the primary captures a full snapshot instead:

1. The primary captures a snapshot at one sequence number.
2. The snapshot holds every live scope and every visible key/value pair.
3. The primary acknowledges the stream with `Empty`, then sends `ReplicationSnapshot`.
4. The replica deletes local keys and scopes that are absent from the snapshot.
5. The replica writes every snapshot entry and advances to the snapshot sequence.

The primary then streams live frames from the snapshot sequence. The replica resumes the frame stream from that sequence.

The replica also handles a `WatchCursorExpired` error. This error means that the primary cannot serve the cursor and cannot build a snapshot. The error carries the oldest available sequence. The replica moves its cursor to that sequence and reconnects.

## Consistency levels

Each connection starts from the server default. The default is `Strong` for a standalone or primary node and `Eventual` for a replica. A client changes the level for its own connection with `AsyncClient::set_consistency` or `StorkvPoolOptions::consistency`.

| Level                                          | Primary behavior       | Replica behavior                                                       |
| :--------------------------------------------- | :--------------------- | :--------------------------------------------------------------------- |
| `Consistency::Strong`                          | Serve reads and writes | Reject data reads and writes with `NotPrimary`                         |
| `Consistency::BoundedStaleness { max_lag_ms }` | Serve reads and writes | Serve reads while lag stays at or below the bound; else `StaleReplica` |
| `Consistency::Eventual`                        | Serve reads and writes | Serve reads at any lag                                                 |

The server measures replica lag from the `sent_at_ms` value on the newest applied frame. A `StaleReplica` error carries the current lag and the requested bound.

A write is always rejected on a replica. The consistency level does not change this rule.

## Read-only compatibility front ends

The Redis, Memcached, and etcd front ends also serve a replica. A write returns a protocol-specific error:

| Front end | Write result                                            |
| :-------- | :------------------------------------------------------ |
| Redis     | `READONLY You can't write against a read only replica.` |
| Memcached | `SERVER_ERROR replica is read-only`                     |
| etcd      | HTTP 400 with etcd code `FAILED_PRECONDITION`           |

Read commands return local replica state. Use a consistency-aware native client, REST, or gRPC client when the read must meet a lag bound.

## Limits

Replication has these limits:

- No quorum. The primary does not wait for a replica acknowledgement.
- No leader election.
- No automatic failover. A promoted replica is a manual operation.
- No conflict resolution. A replica accepts frames in sequence order and rejects a write.

A primary failure loses the frames that it did not send. A replica can serve stale reads. Plan a manual promotion and a client failover list.

## Container example

The repository `docker-compose.yml` defines a `replica` profile. Start the primary and the replica together:

```bash
docker compose --profile replica up -d
```

The replica reads from `storkv://storkv:7878`, stores its data in the `storkv-replica-data` volume, and publishes the native listener on host port `7978`. Read [Container deployment](container-deployment.md) for the image and volume layout.

## Related guides

- [Configuration](configuration.md)
- [TLS and authentication](tls-and-authentication.md)
- [Architecture](../concepts/architecture.md)
- [Error codes](../reference/error-codes.md)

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
