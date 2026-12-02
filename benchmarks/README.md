# StorKV Benchmarks

The `storkv-benchmarks` harness measures StorKV throughput and latency. It runs the engine inside the harness process or against a network server. It also provisions Docker resource tiers and runs a SIGKILL crash-recovery audit.

## Related Docs

- [StorKV overview](../README.md)
- [Multi-protocol showcase](../showcase/README.md)
- [Configuration presets](../presets/README.md)
- [Benchmark results](RESULTS.md)

## Build

Build the harness from the repository root:

```bash
cargo build --release -p storkv-benchmarks
```

The binary is `target/release/storkv-benchmarks`. The examples below use `cargo run`.

## Quick run with xtask

The `bench` task prints the system specifications and runs a short benchmark:

```bash
cargo xtask bench
cargo xtask bench 10
cargo xtask bench 300 --mode server --target 127.0.0.1:7878 --output bench-server-wa.json
```

The optional positional value is the measurement window in seconds. The default is `5`. The default workload is `w-a` with the `zipf` distribution, the logical CPU count for threads, and embedded mode. The task uses a `2` second warmup and `50000` keys.

| Flag | Values | Default | Purpose |
| --- | --- | --- | --- |
| `SECONDS` | seconds | `5` | Measurement window |
| `--duration-secs` | seconds | `5` | Measurement window, replaces `SECONDS` |
| `--workload` | YCSB name | `w-a` | Workload |
| `--distribution` | key pattern | `zipf` | Key distribution |
| `--threads` | count | logical CPUs | Worker count |
| `--mode` | `embedded`, `server` | `embedded` | Execution mode |
| `--target` | `HOST:PORT` | none | Server listener, required in server mode |
| `--output` | path | none | JSON report path |

The task removes its temporary embedded data directory after the run.


## Embedded benchmarks

Embedded mode opens `storkv-core` in the harness process. It creates a scope named `bench` and enables background compaction. The harness writes the database to a temporary directory unless `--data-dir` selects a path.

```bash
cargo run --release -p storkv-benchmarks -- \
  --mode embedded \
  --workload w-load \
  --distribution sequential \
  --operations 100000 \
  --threads 4 \
  --data-dir ./data/bench
```

The measurement window controls the run time. The `--operations` value sets the workload offset per worker. The default profile runs for a short check.

## Server benchmarks

Server mode sends requests to a running `storkvd`. Select the transport with `--transport` and the listener with `--target`.

```bash
# Native TCP
cargo run --release -p storkv-benchmarks -- \
  --mode server --transport native --target 127.0.0.1:7878 --workload w-a

# HTTP REST
cargo run --release -p storkv-benchmarks -- \
  --mode server --transport http --target 127.0.0.1:8080 --workload w-b

# Redis RESP
cargo run --release -p storkv-benchmarks -- \
  --mode server --transport redis --target 127.0.0.1:6379 --workload w-a

# etcd v3 JSON over HTTP
cargo run --release -p storkv-benchmarks -- \
  --mode server --transport etcd --target 127.0.0.1:8080 --workload w-d
```

| Transport | Target example | Protocol |
| --- | --- | --- |
| `native` | `127.0.0.1:7878` | Native `STORKPRT` |
| `http` | `127.0.0.1:8080` | HTTP REST |
| `redis` | `127.0.0.1:6379` | Redis RESP |
| `etcd` | `127.0.0.1:8080` | etcd v3 JSON |

The native adapter creates the `bench` scope. The HTTP and etcd adapters use the `default` scope. The Redis adapter sends plain `GET` and `SET` commands.

The HTTP, Redis, and etcd adapters open one TCP connection for each operation. The native adapter keeps one client connection. The HTTP, Redis, and etcd adapters return a zero count for range scans.

## Workloads

The harness implements the YCSB core workload mix.

| Flag value | Operation mix |
| --- | --- |
| `w-load` | 100 percent insert |
| `w-a` | 50 percent read, 50 percent update |
| `w-b` | 95 percent read, 5 percent update |
| `w-d` | 95 percent read, 5 percent insert |
| `w-e` | 95 percent range scan, 5 percent insert |
| `w-f` | 50 percent read, 50 percent read-modify-write |

## Key distributions

| Flag value | Access pattern |
| --- | --- |
| `sequential` | Monotonic keys |
| `uniform` | Equal probability over the keyspace |
| `zipf` | 90 percent of operations hit 10 percent of keys |
| `range` | Contiguous ranges with a stride of 100 keys |

## Value entropy

Use `--entropy random` for incompressible bytes. Use `--entropy json` for compressible JSON text.

## Closed-loop and open-loop pacing

By default the harness runs closed-loop. Each worker sends the next operation when the previous operation completes. The run continues for the warmup and measurement windows.

Set `--rate` to run open-loop. The value is the global arrival rate in operations per second. The harness schedules each operation at its target time and sleeps until that time. Omit `--rate` for closed-loop mode.

```bash
cargo run --release -p storkv-benchmarks -- \
  --mode server --transport native --target 127.0.0.1:7878 \
  --workload w-b --threads 8 --rate 20000
```

## Duration profiles

| Profile | Warmup | Measurement |
| --- | ---: | ---: |
| `quick` | 1 second | 3 seconds |
| `full` | 300 seconds | 1500 seconds |

Use `--warmup-secs` and `--measure-secs` to override the profile. The report excludes warmup samples.

## Docker tier provisioning

The harness can start a database container with CPU and memory limits. Build the showcase image first:

```bash
docker build -f showcase/Dockerfile -t storkv-showcase .
```

Provision one tier:

```bash
cargo run --release -p storkv-benchmarks -- \
  --tier t2 --docker-image storkv-showcase:latest
```

| Tier | vCPU | Memory | CPU set |
| --- | ---: | ---: | --- |
| `t1` | 2 | 4 GiB | `0,2` |
| `t2` | 4 | 8 GiB | `0,2,4,6` |
| `t3` | 2 | 8 GiB | `0,2` |
| `t4` | 4 | 16 GiB | `0,2,4,6` |
| `t5` | 2 | 16 GiB | `0,2` |

The provision action creates the `kv-bench-net` network and the `kv_bench_vol` volume. It starts the `kv-target` container with the selected limits. It does not publish a host port. Publish a port or run the harness on the same network before a server benchmark.

Remove all benchmark Docker resources:

```bash
cargo run --release -p storkv-benchmarks -- --purge
```

## SIGKILL crash-recovery audit

The `--chaos` action checks write durability after an abrupt container stop.

```bash
cargo run --release -p storkv-benchmarks -- \
  --chaos --docker-image storkv-showcase:latest
```

The audit performs these steps:

1. Start `kv-target` and publish port `37878` on `127.0.0.1`.
2. Wait for a healthy native listener.
3. Write the `chaos:sentinel` key and read it back.
4. Send `SIGKILL` to the container, then start it again.
5. Wait for health and read the sentinel key again.

The audit prints JSON with the time to ready and the integrity result. A missing or changed sentinel value fails the audit. The image must write data to `/data` and serve native traffic on port `7878`.

## Command line flags

| Flag | Values | Default | Purpose |
| --- | --- | --- | --- |
| `--mode` | `embedded`, `server` | `embedded` | Execution mode |
| `--transport` | `native`, `http`, `redis`, `etcd` | `native` | Server transport |
| `--target` | `HOST:PORT` | none | Server listener |
| `--workload` | `w-load`, `w-a`, `w-b`, `w-d`, `w-e`, `w-f` | `w-load` | YCSB workload |
| `--distribution` | `sequential`, `uniform`, `zipf`, `range` | `sequential` | Key access pattern |
| `--entropy` | `random`, `json` | `random` | Value entropy |
| `--key-size` | bytes | `16` | Key size |
| `--value-size` | bytes | `128` | Value size |
| `--keys` | count | `1000` | Distinct key count |
| `--operations` | count | `10000` | Measured operation count |
| `--threads` | count | `1` | Concurrent workers |
| `--rate` | operations per second | none | Open-loop arrival rate |
| `--profile` | `quick`, `full` | `quick` | Duration profile |
| `--warmup-secs` | seconds | profile value | Warmup window |
| `--measure-secs` | seconds | profile value | Measurement window |
| `--data-dir` | path | temporary directory | Embedded data directory |
| `--output` | path | none | JSON report path |
| `--tier` | `t1`, `t2`, `t3`, `t4`, `t5` | none | Docker tier |
| `--docker-image` | image name | `storkv-showcase:latest` | Container image |
| `--purge` | flag | off | Remove Docker resources and exit |
| `--chaos` | flag | off | Run the crash audit and exit |

## Report output

The harness prints a JSON document and a Markdown table to stdout. The table holds one row for each measurement second. Each row reports operations per second, MiB per second, and resident memory. It also reports p50, p99, p99.9, and maximum latency.

`--output` writes the JSON document to a file. The stdout output remains available.

## Verification

Run the harness tests from the repository root:

```bash
cargo test -p storkv-benchmarks
```
