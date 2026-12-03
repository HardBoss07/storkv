<p align="left">
  <img alt="StorKV" src="../../assets/logo.svg" width="44" height="44" />
</p>

# Conditional writes and merge operators

StorKV stores a value in one round trip when the current state matches a condition. This operation is `put_if`. StorKV also applies a merge operator to an existing value without a read and a write. This page shows both operations.

Read [MVCC and transactions](../concepts/mvcc-and-transactions.md) for the commit rules.

## Conditional write conditions

A conditional write compares the newest visible state. These are the four `PutCondition` variants:

| Variant                | Match rule                            | Notes                            |
| :--------------------- | :------------------------------------ | :------------------------------- |
| `Absent`               | The key is absent or expired          | Use for create-if-missing writes |
| `Present`              | The key is present and not expired    | Use for update-if-present writes |
| `ExpectedSeq(u64)`     | The visible version has this sequence | Compare with a `seq` from a read |
| `ExpectedValue(bytes)` | The visible value equals these bytes  | Compares the full value          |

The result is `PutIfResult`:

- `Applied { seq }` means the condition matched and the write committed.
- `Conflict { current_seq, current_value }` means the condition did not match. Both fields are `None` when the key is absent.

A conflict is not an error. Read the new state and retry.

## Merge operands

A merge reads the current value and the operand, then writes one result. These are the seven `MergeOp` variants:

| Variant                         | Base type                | Result type | Edge rules                                                        |
| :------------------------------ | :----------------------- | :---------- | :---------------------------------------------------------------- |
| `CounterAdd(i64)`               | ASCII `i64` or 8-byte LE | ASCII `i64` | A missing value is 0. A bad value is 0. The sum wraps on overflow |
| `AppendBytes { data, max_len }` | Bytes                    | Bytes       | `max_len` keeps only the newest bytes. `None` keeps all           |
| `MaxI64(i64)`                   | ASCII `i64` or 8-byte LE | ASCII `i64` | A missing value uses the operand. A bad value parses as 0         |
| `MinI64(i64)`                   | ASCII `i64` or 8-byte LE | ASCII `i64` | A missing value uses the operand. A bad value parses as 0         |
| `BitOr(u64)`                    | ASCII `u64` or 8-byte LE | ASCII `u64` | A bad value is 0. The result is decimal text                      |
| `BitAnd(u64)`                   | ASCII `u64` or 8-byte LE | ASCII `u64` | A bad value is 0. The result is decimal text                      |
| `Custom(Bytes)`                 | Bytes                    | Bytes       | The operand replaces the value                                    |

Each numeric operator reads its base value as an 8-byte little-endian integer or as ASCII text. A merge stores an integer result as ASCII decimal text.

## SDK example

The `storkv-sdk` crate exposes `put_if` on a `Scope` and on a `Transaction`. It also exposes one helper for each merge operand.

```rust
use std::time::Duration;
use storkv_sdk::{MergeOp, PutCondition, PutIfResult};

let result = scope
    .put_if("user:42", &PutCondition::Absent, "active", None)
    .await?;
match result {
    PutIfResult::Applied { seq } => println!("stored at {seq}"),
    PutIfResult::Conflict { current_seq, .. } => println!("current {current_seq:?}"),
    _ => {}
}

scope.counter_add("user:42:logins", 1).await?;
scope.append_bytes("events:log", b"started\n", Some(4096)).await?;
scope.merge("score:best", MergeOp::MaxI64(100)).await?;
scope.put_if("user:42", &PutCondition::Present, "active", Some(Duration::from_secs(60))).await?;
```

The merge helpers are `counter_add`, `append_bytes`, `max_i64`, `min_i64`, `bit_or`, `bit_and`, and `merge`. A transaction has the same helpers through `Transaction::merge` and its typed wrappers.

## Rust client example

The `AsyncClient` and `SyncClient` expose `put_if` and `merge`:

```rust
use storkv_proto::WirePutCondition;

let result = client
    .put_if(&scope, b"user:42", &WirePutCondition::Absent, b"active", None)
    .await?;

client
    .merge(&scope, b"user:42:logins", storkv_proto::WireMergeOp::CounterAdd(1))
    .await?;
```

## REST example

The REST route is `POST /v1/scopes/{scope}/put-if/{key}`. The body needs `value_b64` and a `condition` object. REST JSON fields use `snake_case`, for example `value_b64` and `current_seq`. The gRPC Proto3 JSON mapping uses `camelCase`.

```bash
curl -sS -X POST http://127.0.0.1:8080/v1/scopes/default/put-if/user:42 \
  -H 'content-type: application/json' \
  -d '{
    "value_b64": "YWN0aXZl",
    "condition": {"kind": "expected_seq", "seq": 18422}
  }'
```

```json
{ "applied": true, "seq": 18423 }
```

A conflict returns `applied: false` with `current_seq` and `current_value_b64`. Read [HTTP and RPC API](../reference/http-and-rpc-api.md#conditional-write) for every condition kind.

The REST merge route is `POST /v1/scopes/{scope}/merge/{key}`. It accepts every wire operand. Read [HTTP and RPC API](../reference/http-and-rpc-api.md#merge) for the field names.

## gRPC example

The gRPC service exposes `Merge`, but it has no `PutIf` RPC. Use the native client, the REST route, or the SDK for a conditional write. This `grpcurl` call applies a counter merge:

```bash
grpcurl -plaintext -import-path proto -proto storkv/v1/storkv.proto \
  -d '{"scope_id":1,"key":"dXNlcjo0Mjpsb2dpbnM=","op":{"kind":"COUNTER_ADD","i64_value":1}}' \
  127.0.0.1:9090 storkv.v1.Storkv/Merge
```

Read [gRPC API](../reference/grpc-api.md) for the message fields.

## C ABI example

The C ABI exports `storkv_put_if`. It also exports the `StorkvPutCondition` and `StorkvPutIfResult` types:

```c
StorkvPutCondition condition = {
    .kind = ExpectedSeq,
    .expected_seq = 18422,
};
StorkvPutIfResult result;
StorkvStatus status = storkv_put_if(
    scope, slice_of("user:42"), &condition, slice_of("active"), 0, &result);
```

`applied` is `1` on a match. On a mismatch, `applied` is `0` and `seq` is the current sequence, or `0` when the key is absent. A `ttl_ms` value of `0` writes a permanent key.

The C ABI has no merge function. Merge operators are available through the Rust core, the Rust client, the SDK, REST, and gRPC. Use one of these paths until the C ABI exports merge.

## Binding support

The C ABI exports `storkv_put_if`, and the C binding calls it. The C++, Python, Java, and TypeScript libraries do not wrap the function yet. These libraries can call the exported function directly from the shared library.

No binding exposes a merge operator function. A non-Rust application that needs a merge can call the REST merge route or send a native `Merge` request.

## Related guides

- [MVCC and transactions](../concepts/mvcc-and-transactions.md)
- [HTTP and RPC API](../reference/http-and-rpc-api.md)
- [Rust SDK](../storkv-sdk/rust.md)
- [C ABI reference](../reference/ffi-c-abi.md)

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
