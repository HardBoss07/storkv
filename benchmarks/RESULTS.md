# StorKV Benchmark Results

This page records one measured run on one machine. The run date is 2026-12-02. The data comes from the JSON reports in this directory.

## Test machine

| Item          | Value                                          |
| ------------- | ---------------------------------------------- |
| OS / Arch     | Windows 11 build 26300 / x86_64                |
| CPU           | 11th Gen Intel(R) Core(TM) i7-1185G7 @ 3.00GHz |
| Logical cores | 8                                              |
| Total RAM     | 31.7 GiB (34048368640 bytes)                   |
| Profile       | release                                        |
| Rustc         | rustc 1.100.0 (0ef1bc386 2026-11-09)           |
| Docker        | 29.8.0                                         |

## Method

The harness ran a release build. Each run had a 5 second warmup and a 300 second measurement window. The report excludes warmup samples. Each run used 8 worker threads.

- Embedded runs used the `bench` scope, a fresh temporary data directory, and background compaction.
- The server run started `storkvd` with `presets/embedded-edge.toml`. The preset uses `strict_fsync` durability and listens on `127.0.0.1:7878`. The harness used the native TCP transport.
- The embedded benchmark scope uses the default scope options, which also use `StrictFsync` durability.

The `mib_per_sec` field in the JSON report is an integer per-second value. It is `0` for every second in these runs because each second transfers less than one MiB. The MiB/sec values below are the total measured bytes divided by 300 seconds.

## Summary

| Run                 | Mode     | Workload | Distribution | Total ops | ops/sec | MiB/sec | p50 us | p99 us | p99.9 us | max us | Write amp | Space amp |
| ------------------- | -------- | -------- | ------------ | --------: | ------: | ------: | -----: | -----: | -------: | -----: | --------: | --------: |
| Embedded load       | embedded | `w-load` | sequential   |    193931 |     646 |   0.089 |  10626 |  38525 |    54601 | 122734 |     1.79x |     1.79x |
| Embedded read-heavy | embedded | `w-b`    | zipf         |   1047499 |    3492 |   0.070 |      3 |  31473 |    50898 | 284977 |     1.00x |     1.00x |
| Server mixed        | server   | `w-a`    | zipf         |    170649 |     569 |   0.043 |   8724 |  56403 |    77329 | 188539 |     1.00x |     1.00x |

The `ops/sec` value is the mean of the 300 one-second samples. The latency values are overall percentiles for the full window.

## Embedded write-heavy sequential load

Command:

```bash
cargo run --release -p storkv-benchmarks -- \
  --mode embedded --workload w-load --distribution sequential \
  --keys 100000 --threads 8 --warmup-secs 5 --measure-secs 300 \
  --output bench-embedded-load.json
```

| Metric              |         Value |
| ------------------- | ------------: |
| Total operations    |        193931 |
| Mean throughput     |   646 ops/sec |
| Minimum second      |   567 ops/sec |
| Maximum second      |   672 ops/sec |
| Total bytes         |     26.63 MiB |
| Mean throughput     | 0.089 MiB/sec |
| p50 latency         |      10626 us |
| p99 latency         |      38525 us |
| p99.9 latency       |      54601 us |
| Maximum latency     |     122734 us |
| Write amplification |         1.79x |
| Space amplification |         1.79x |

The throughput is stable. The first ten seconds range from 647 to 672 ops/sec. The last ten seconds range from 614 to 658 ops/sec. Both amplification fields stay at 1.79x in all 300 samples. The run shows no amplification growth and no large compaction stall.

## Embedded read-heavy Zipfian workload

Command:

```bash
cargo run --release -p storkv-benchmarks -- \
  --mode embedded --workload w-b --distribution zipf \
  --keys 100000 --threads 8 --warmup-secs 5 --measure-secs 300 \
  --output bench-embedded-wb.json
```

| Metric              |         Value |
| ------------------- | ------------: |
| Total operations    |       1047499 |
| Mean throughput     |  3492 ops/sec |
| Minimum second      |   213 ops/sec |
| Maximum second      | 16525 ops/sec |
| Total bytes         |     21.10 MiB |
| Mean throughput     | 0.070 MiB/sec |
| p50 latency         |          3 us |
| p99 latency         |      31473 us |
| p99.9 latency       |      50898 us |
| Maximum latency     |     284977 us |
| Write amplification |         1.00x |
| Space amplification |         1.00x |

The workload is 95 percent read and 5 percent update. The overall p50 of 3 us shows that most reads complete in a few microseconds. The write path sets the tail because each update waits for the WAL fsync.

Throughput is not flat. The first ten seconds range from 14900 to 16525 ops/sec. The last ten seconds range from 1285 to 1783 ops/sec. The lowest second is second 128 with 213 ops/sec, p99 of 184152 us, and a maximum of 284977 us. Seconds 56 to 58 also drop to 298 to 336 ops/sec. These short low-throughput windows show that background compaction pauses the read path. Both amplification fields stay at 1.00x for all 300 samples.

## Server native TCP mixed workload

Command:

```bash
storkvd --config presets/embedded-edge.toml
cargo run --release -p storkv-benchmarks -- \
  --mode server --transport native --target 127.0.0.1:7878 \
  --workload w-a --distribution zipf --keys 50000 --threads 8 \
  --warmup-secs 5 --measure-secs 300 --output bench-server-wa.json
```

| Metric              |         Value |
| ------------------- | ------------: |
| Total operations    |        170649 |
| Mean throughput     |   569 ops/sec |
| Minimum second      |   117 ops/sec |
| Maximum second      |  1212 ops/sec |
| Total bytes         |     13.02 MiB |
| Mean throughput     | 0.043 MiB/sec |
| p50 latency         |       8724 us |
| p99 latency         |      56403 us |
| p99.9 latency       |      77329 us |
| Maximum latency     |     188539 us |
| Write amplification |         1.00x |
| Space amplification |         1.00x |

The workload is 50 percent read and 50 percent update over 50000 keys. The first ten seconds range from 1066 to 1212 ops/sec. The last ten seconds range from 241 to 882 ops/sec. The lowest samples are seconds 55 to 57 with 117, 135, and 142 ops/sec. The p99 at second 56 is 124694 us. The last four samples fall to 241 to 268 ops/sec. These samples show a compaction stall and a slower final window. Both amplification fields stay at 1.00x for all 300 samples.

## Crash recovery after SIGKILL

The Docker audit ran against `storkv-showcase:latest`. The image runs as a non-root user. The named volume `kv_bench_vol` must be writable by user 65532, so the test host changed the volume ownership before the audit.

Audit output:

```json
{
  "integrity_percent": 100,
  "sentinel_verified": true,
  "time_to_ready_ms": 3,
  "time_to_ready_secs": 0
}
```

The sentinel value survived the SIGKILL. The time from the container start command to a healthy native listener was 3 ms. The audit then purged the network, the volume, and the container.

## Durability and fsync trade-off

All three runs use `StrictFsync` durability. Each write waits for the write-ahead log to sync before the call returns. This policy prevents the loss of acknowledged writes after a crash. The crash audit confirms this result for the sentinel key.

The cost is visible in the results:

- The embedded sequential load reaches 646 writes per second with 8 workers.
- The embedded read-heavy run has a 3 us p50 for reads and a 31 ms p99 for the mixed write tail.
- The server mixed run has a 8.7 ms p50 and a 56 ms p99 because half of the operations are durable writes.

A buffered durability policy would raise write throughput. It would also risk the loss of recent acknowledged writes. This run did not measure the buffered policy.

## Report files

The exact data for this page is in these files:

- `bench-embedded-load.json`
- `bench-embedded-wb.json`
- `bench-server-wa.json`

The report computes write amplification and space amplification from the same directory-size to logical-bytes ratio. The two fields are therefore equal in every sample.
