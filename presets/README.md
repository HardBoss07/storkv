# StorKV Configuration Presets

Each file is a complete `storkv.toml` configuration. Start a preset with:

```bash
cargo run --release -p storkv-server --bin storkvd -- --config presets/embedded-edge.toml
```

The presets use relative paths. Run the command from the repository root.

## Profiles

- `embedded-edge.toml`: One local listener and strict durability.
- `redis-cache.toml`: Native and Redis RESP listeners with TTL retention.
- `etcd-sidecar.toml`: Native and HTTP listeners for the etcd v3 API.
- `single-node-prod.toml`: Strict administration and scheduled backups.

## Check a preset

`storkvd` rejects unknown keys and invalid values at startup. To check a file
without starting listeners, run the preset validation test:

```bash
cargo test -p storkv-benchmarks presets
```

The etcd v3 API uses the HTTP listener. Send etcd requests to `/v3/kv/*` and
`/v3/lease/*`.

## Related Docs

- [Multi-protocol showcase](../showcase/README.md) runs every transport at the same time.
- [Benchmarks](../benchmarks/README.md) measures throughput, latency, and crash recovery.
