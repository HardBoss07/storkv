<p align="left">
  <img alt="StorKV" src="../../assets/logo.svg" width="44" height="44" />
</p>

# gRPC API

`storkvd` serves two gRPC services from one listener. The data service is `storkv.v1.Storkv`. The admin service is `storkv.v1.StorkvAdmin`. Both use the proto3 definition in `proto/storkv/v1/storkv.proto`.

Start the listener with `--grpc-listen` or `STORKV_GRPC_LISTEN`:

```bash
./target/release/storkvd --data-dir ./data/storkv --grpc-listen 127.0.0.1:9090
```

The listener speaks plaintext HTTP/2 (h2c). It has no TLS. Put a TLS proxy in front of it when you need encryption. Read [TLS and authentication](../operations/tls-and-authentication.md) for the token rule.

## Data service

| RPC           | Request              | Reply                |
| :------------ | :------------------- | :------------------- |
| `Ping`        | `Empty`              | `PingReply`          |
| `Health`      | `Empty`              | `PingReply`          |
| `Get`         | `GetRequest`         | `GetReply`           |
| `Put`         | `PutRequest`         | `Empty`              |
| `Delete`      | `DeleteRequest`      | `Empty`              |
| `DeleteRange` | `DeleteRangeRequest` | `Empty`              |
| `Merge`       | `MergeRequest`       | `Empty`              |
| `Scan`        | `ScanRequest`        | `ScanReply`          |
| `BeginTx`     | `Empty`              | `BeginTxReply`       |
| `Commit`      | `CommitRequest`      | `CommitReply`        |
| `CreateScope` | `CreateScopeRequest` | `ScopeRef`           |
| `DropScope`   | `ScopeRef`           | `Empty`              |
| `Watch`       | `WatchRequest`       | stream `ChangeEvent` |
| `Telemetry`   | `Empty`              | `TelemetryReply`     |

`GetReply` holds `found`, `value`, `expires_at_ms`, and `seq`. A permanent key returns `expires_at_ms` as `0`.

`PutRequest` holds `scope_id`, `key`, `value`, and `ttl_ms`. A `ttl_ms` value of `0` writes a permanent key.

`MergeRequest` holds `scope_id`, `key`, and a `MergeOp`. The `MergeOp.Kind` values are `COUNTER_ADD`, `CUSTOM`, `APPEND_BYTES`, `MAX_I64`, `MIN_I64`, `BIT_OR`, and `BIT_AND`. The legacy `counter_delta` and `custom` fields are also present.

`ScanRequest` holds `scope_id`, `start_key`, `end_key`, and `prefix`. An empty field is unbounded.

`CommitRequest` holds `read_seq`, `read_set`, and `write_set`. Each `Mutation` has a `kind`: `0` put, `1` delete, `2` merge, `3` delete range.

The data service has no `PutIf` RPC. Use `Merge` for a merge operator. Use the REST route or a native client for a conditional write. Read [Conditional writes and merge operators](../guides/conditional-writes-and-merge.md).

## Admin service

| RPC              | Request               | Reply               |
| :--------------- | :-------------------- | :------------------ |
| `AdminStats`     | `Empty`               | `TelemetryReply`    |
| `Checkpoint`     | `CheckpointRequest`   | `Empty`             |
| `Compact`        | `CompactRequest`      | `Empty`             |
| `CreateSnapshot` | `ScopeRef`            | `Empty`             |
| `UnpinSnapshot`  | `ScopeRef`            | `Empty`             |
| `TriggerBackup`  | `BackupRequest`       | `BackupReply`       |
| `BackupStatus`   | `Empty`               | `BackupStatusReply` |
| `VerifyBackup`   | `VerifyBackupRequest` | `VerifyBackupReply` |
| `ListBackups`    | `Empty`               | `ListBackupsReply`  |

The admin service follows the shared admin policy. A call needs an admin connection or the admin token when `--strict-admin` is active. Pass the token in the `x-storkv-admin-token` metadata key or as a bearer token:

```bash
grpcurl -plaintext \
  -H "x-storkv-admin-token: $STORKV_ADMIN_TOKEN" \
  -import-path proto -proto storkv/v1/storkv.proto \
  127.0.0.1:9090 storkv.v1.StorkvAdmin/BackupStatus
```

## Error mapping

The server maps each wire error to one gRPC status code:

| Wire error                                                     | gRPC code             |
| :------------------------------------------------------------- | :-------------------- |
| `Unauthorized`                                                 | `PERMISSION_DENIED`   |
| `ScopeNotFound`, `ScopeIdNotFound`, `SnapshotNotFound`         | `NOT_FOUND`           |
| `WriteConflict`                                                | `ABORTED`             |
| `WatchCursorExpired`                                           | `OUT_OF_RANGE`        |
| `NotPrimary`                                                   | `FAILED_PRECONDITION` |
| `StaleReplica`                                                 | `UNAVAILABLE`         |
| `ScopeAlreadyExists`                                           | `ALREADY_EXISTS`      |
| `TooManySubscribers`, `ReplayBudgetExceeded`                   | `RESOURCE_EXHAUSTED`  |
| `KeyTooLarge`, `ValueTooLarge`, `InvalidOperation`, `Protocol` | `INVALID_ARGUMENT`    |
| `Io`, `Corruption`                                             | `INTERNAL`            |
| every other wire error                                         | `UNKNOWN`             |

## Call example

The server has no gRPC reflection. Give `grpcurl` the proto file:

```bash
grpcurl -plaintext \
  -import-path proto -proto storkv/v1/storkv.proto \
  -d '{"scopeId": 1, "key": "a2V5"}' \
  127.0.0.1:9090 storkv.v1.Storkv/Get
```

Proto3 encodes bytes fields as base64 in JSON. The example reads the key `key` from scope `1`.

## Related guides

- [Native protocol](native-protocol.md)
- [HTTP and RPC API](http-and-rpc-api.md)
- [TLS and authentication](../operations/tls-and-authentication.md)
- [Error codes](error-codes.md)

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
