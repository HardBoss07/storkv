<p align="left">
  <img alt="StorKV" src="../../assets/logo.svg" width="44" height="44" />
</p>

# Native protocol

The native protocol carries requests and responses over one TCP or Unix socket connection. It uses a binary frame format with a fixed header and one opcode byte. A client and a server exchange frames in both directions on the same connection.

The protocol name is `STORKPRT`. The current version is `1`. Read [SPEC.md](../../SPEC.md) for the full field tables and the storage contract.

## Frame layout

A frame starts with a 4-byte length prefix. The prefix counts every byte after itself. It does not include its own 4 bytes.

| Offset | Size | Field        | Encoding | Value                        |
| :----- | :--- | :----------- | :------- | :--------------------------- |
| 0      | 4    | length       | u32 BE   | Bytes after the prefix       |
| 4      | 8    | magic        | ASCII    | `STORKPRT`                   |
| 12     | 2    | version      | u16 BE   | `1`                          |
| 14     | 8    | request_id   | u64 LE   | Correlation identifier       |
| 22     | 1    | payload type | u8       | `1` request, `2` response    |
| 23     | n    | payload      | bytes    | One opcode byte, then fields |

The length prefix is big-endian. The request identifier and every body integer are little-endian. The server echoes the request identifier in the response.

The server rejects a frame whose length prefix exceeds `MAX_FRAME_SIZE` (64 MiB) with a `Protocol` error. The server also rejects a wrong magic, a wrong version, and an unknown payload type.

## Annotated Ping frame

This is one complete request frame. It sends `Ping` with request identifier `1`:

```text
00 00 00 14              length = 20 bytes
53 54 4F 52 4B 50 52 54  magic = "STORKPRT"
00 01                    version = 1
01 00 00 00 00 00 00 00  request_id = 1
01                       payload type = request
00                       opcode = Ping
```

The server replies with a `Pong` response frame. The reply uses payload type `2` and response opcode `0`.

## Request opcodes

Each request starts with one opcode byte. Fields follow in the order of the opcode table.

| Opcode | Request                | Main fields                                           |
| :----- | :--------------------- | :---------------------------------------------------- |
| 0      | `Ping`                 | none                                                  |
| 1      | `Get`                  | `scope_id`, `key`                                     |
| 2      | `Put`                  | `scope_id`, `key`, `val`                              |
| 3      | `PutWithTtl`           | `scope_id`, `key`, `val`, `ttl`                       |
| 4      | `Delete`               | `scope_id`, `key`                                     |
| 5      | `DeleteRange`          | `scope_id`, `start_key`, `end_key`                    |
| 6      | `Merge`                | `scope_id`, `key`, `op`                               |
| 7      | `Scan`                 | `scope_id`, bounds, `limit`, `reverse`, `keys_only`   |
| 8      | `ScanPrefix`           | `scope_id`, `prefix`, `limit`, `reverse`, `keys_only` |
| 9      | `TxCommit`             | `read_seq`, `read_set`, `write_set`                   |
| 10     | `CreateScope`          | `name`, `options`                                     |
| 11     | `DropScope`            | `name`                                                |
| 12     | `CreateSnapshot`       | `name`                                                |
| 13     | `UnpinSnapshot`        | `name`                                                |
| 14     | `Checkpoint`           | `dest_dir`                                            |
| 15     | `Compact`              | none                                                  |
| 16     | `WatchSubscribe`       | none                                                  |
| 17     | `TelemetryQuery`       | none                                                  |
| 18     | `HealthCheck`          | none                                                  |
| 19     | `TxBegin`              | none                                                  |
| 20     | `AdminStats`           | none                                                  |
| 21     | `TriggerBackup`        | `wait`                                                |
| 22     | `BackupStatus`         | none                                                  |
| 23     | `VerifyBackup`         | `target_seq`                                          |
| 24     | `ListBackups`          | none                                                  |
| 25     | `KeyMeta`              | `scope_id`, `key`                                     |
| 26     | `WatchFrom`            | `from_seq`                                            |
| 27     | `ReplicationStart`     | `from_seq`                                            |
| 28     | `ConfigureConsistency` | `consistency`                                         |
| 29     | `PutIf`                | `scope_id`, `key`, `condition`, `val`, `ttl`          |
| 30     | `CompactRange`         | `scope`, `start`, `end`                               |
| 31     | `GetWithMeta`          | `scope_id`, `key`                                     |
| 32     | `AuthenticateAdmin`    | `token`                                               |

A native connection presents the shared admin token with `AuthenticateAdmin`. The server compares the token with its configured admin token. A valid token returns `Empty`. An invalid token or a server without an admin token returns `Unauthorized`.

## Response opcodes

Each response starts with one opcode byte. A failed request uses the `Error` opcode.

| Opcode | Response              | Main fields                                 |
| :----- | :-------------------- | :------------------------------------------ |
| 0      | `Pong`                | none                                        |
| 1      | `Empty`               | none                                        |
| 2      | `Value`               | optional `value`                            |
| 3      | `Scan`                | ordered key/value pairs                     |
| 4      | `Scope`               | `scope_id`, `name`                          |
| 5      | `Telemetry`           | telemetry snapshot                          |
| 6      | `HealthOk`            | none                                        |
| 7      | `WatchEvent`          | one change event                            |
| 8      | `TxStarted`           | `read_seq`                                  |
| 9      | `AdminStats`          | admin statistics                            |
| 10     | `BackupStatus`        | backup status                               |
| 11     | `BackupReport`        | backup report                               |
| 12     | `BackupVerifyReport`  | verification report                         |
| 13     | `BackupCatalog`       | backup entries                              |
| 14     | `KeyMeta`             | optional `expires_at_ms` and `seq`          |
| 15     | `ReplicationFrame`    | `sent_at_ms`, `frame`                       |
| 16     | `ReplicationSnapshot` | `snapshot_seq`, `scopes`, `entries`         |
| 17     | `PutIf`               | applied sequence, or current sequence/value |
| 255    | `Error`               | wire error code and fields                  |

Read [Error codes](error-codes.md) for the stable wire error tags. Read [HTTP and RPC API](http-and-rpc-api.md) for the REST and JSON-RPC mapping.

## Related guides

- [Error codes](error-codes.md)
- [HTTP and RPC API](http-and-rpc-api.md)
- [Transports](../guides/transports.md)
- [Architecture](../concepts/architecture.md)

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
