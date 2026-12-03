<p align="left">
  <img alt="StorKV" src="../../assets/logo.svg" width="44" height="44" />
</p>

# BENCHMARK_PLAN.md

## 1. Objectives & Architectural Scope

This plan defines a reproducible, cross-architecture benchmark suite to evaluate a dual-mode persistent key-value (KV) database against industry-standard storage engines and network databases.

- **Dual-Mode Isolation:** Separate raw storage engine efficiency (**Embedded Mode**) from network stack, serialization, and thread-scheduling overhead (**Standalone Server Mode**).
- **Stability Over Burst Averages:** Measure sustained performance over 20-30 minute windows to capture background maintenance (LSM compaction, B-tree checkpoints, garbage collection) rather than short RAM-cached bursts.
- **Cloud-Representative Constraints:** Emulate standard cloud virtual machine CPU-to-RAM ratios on a single Windows workstation using strict cgroup limits, physical core pinning, and isolated Linux storage volumes.

## 2. Target Systems & Industry Baselines

### Mode A: Embedded Storage Engines (In-Process / FFI)

Tested directly within the benchmark harness process to measure pure disk I/O, caching, concurrency control, and memory efficiency without TCP or protocol overhead.

| System                      | Storage Architecture             | Primary Baseline Role                                                   |
| --------------------------- | -------------------------------- | ----------------------------------------------------------------------- |
| **Custom KV DB (Embedded)** | Target under test                | Primary evaluation subject                                              |
| **RocksDB**                 | Log-Structured Merge-tree (LSM)  | Industry standard for write-heavy embedded KV storage                   |
| **SQLite (WAL Mode)**       | Copy-on-write / WAL B-tree       | Industry standard for transactional B-tree read/range locality          |
| **redb**                    | Copy-on-write MVCC B-tree (Rust) | Modern zero-copy embedded KV baseline                                   |
| **LMDB**                    | Memory-mapped B+ tree            | Baseline for zero-allocation read throughput and OS page-cache reliance |

### Mode B: Standalone Network Servers (TCP / Unix Socket)

Tested as separate daemon processes over an isolated virtual network to evaluate event loops, connection pooling, wire protocol parsing, and multi-client contention.

| System                                 | Storage / Execution Model                 | Primary Baseline Role                                           |
| -------------------------------------- | ----------------------------------------- | --------------------------------------------------------------- |
| **Custom KV DB (Server)**              | Target under test                         | Primary evaluation subject                                      |
| **Valkey 9.2** (AOF enabled)           | In-memory + Append-Only File persistence  | Low-latency RESP protocol and persistence baseline              |
| **Microsoft Garnet 2.2** (Disk-tiered) | Tsavorite hybrid log (RAM + NVMe tiering) | Modern multi-threaded RESP storage-tiered baseline              |
| **PostgreSQL** (Logged KV Table)       | Shared-buffers + WAL B-tree               | Relational durability, MVCC vacuuming, and point/range baseline |
| **etcd** (Single-node)                 | Raft + bbolt (B+ tree)                    | Strict `fsync` durability and metadata-store baseline           |

### Mandatory Durability Control Variable

All systems in a comparison group must be configured to identical durability guarantees before recording numbers:

1. **Strict Durable (`fsync=always`):** Every acknowledged write is flushed to NVMe before returning to the client.
2. **Batched Durable (`fsync=1s`):** Writes append to OS buffers and sync to disk once per second (standard production balance).
3. **Async / Page-Cache Only (`fsync=off`):** Isolates CPU, memory, and internal data structure speed without storage flush bottlenecks.

## 3. Host Hardware & Windows/Docker Isolation Setup

### Host Hardware Baseline

- **Host OS:** Windows 10/11 Pro/Enterprise
- **CPU:** 32 logical threads (16 physical cores with SMT/Hyperthreading)
- **RAM:** 32 GB DDR4/DDR5
- **Storage:** Local NVMe SSD

### WSL2 & Docker Engine Configuration

Docker Desktop on Windows runs Linux containers inside a shared WSL2 virtual machine. Apply these configurations before running any tests:

1. **Configure WSL2 Resource Ceiling (`%UserProfile%\.wslconfig`):**
   Allocate 24 GB RAM and 16 logical processors to WSL2, leaving 8 GB RAM and 16 threads for Windows and background OS tasks. Disable WSL2 swap to prevent silent host disk paging.

```ini
[wsl2]
memory=24GB
processors=16
swap=0
```

Apply changes via PowerShell:

```powershell
wsl --shutdown
```

2. **Storage Rule (Ban Windows `C:\` Bind Mounts):**
   Never mount Windows folders (`-v C:\path:/data`), which route I/O through the slow WSL2 `9P` network filesystem. Always use **Docker named volumes** backed by WSL2's native Linux `ext4` virtual disk (`vhdx`).
3. **Network Rule (Isolated Linux Bridge):**
   Create a dedicated Docker bridge network so database and client containers communicate over internal Linux virtual ethernet rather than Windows Hyper-V NAT:

```bash
docker network create kv-bench-net
```

4. **Sequential Execution & Physical Core Pinning:**

- **Never run database benchmarks in parallel.** Concurrent containers share the physical NVMe controller queue, L3 CPU cache, and host memory bandwidth, causing noisy-neighbor latency spikes.
- **Avoid SMT sibling collisions:** Pin containers to even-numbered logical CPUs (`0,2,4,6`) for the database and odd-numbered logical CPUs (`1,3,5,7`) for the load generator so neither shares physical execution cores.

## 4. Emulated Cloud Infrastructure Tiers

Each database is evaluated across five standard cloud VM tiers (capping at 16 GB RAM to preserve WSL2 and load-generator headroom):

| Tier ID | Tier Profile              | vCPU : RAM     | Ratio | Cloud Instance Equivalent             | `--cpuset-cpus` (DB) | `--memory` / `--memory-swap` |
| ------- | ------------------------- | -------------- | ----- | ------------------------------------- | -------------------- | ---------------------------- |
| **T1**  | Entry VPS / Compute Small | 2 vCPU / 4 GB  | `1:2` | AWS `c6i.large`, Hetzner `CPX22`      | `"0,2"`              | `4g`                         |
| **T2**  | Mid Compute / VPS         | 4 vCPU / 8 GB  | `1:2` | AWS `c6i.xlarge`, Hetzner `CX33`      | `"0,2,4,6"`          | `8g`                         |
| **T3**  | General-Purpose Base      | 2 vCPU / 8 GB  | `1:4` | AWS `m6i.large`, GCP `N2-standard-2`  | `"0,2"`              | `8g`                         |
| **T4**  | General-Purpose Prod      | 4 vCPU / 16 GB | `1:4` | AWS `m6i.xlarge`, GCP `N2-standard-4` | `"0,2,4,6"`          | `16g`                        |
| **T5**  | Memory-Optimized DB       | 2 vCPU / 16 GB | `1:8` | AWS `r6i.large`, Azure `E2s`          | `"0,2"`              | `16g`                        |

### Container Launch Templates

**Target Database Container (Example: Tier T2 — 4 vCPU / 8 GB):**

```bash
docker run -d --rm \
  --name kv-target \
  --network kv-bench-net \
  --cpuset-cpus="0,2,4,6" \
  --memory="8g" \
  --memory-swap="8g" \
  -v kv_bench_vol:/data \
  target-kv-image:latest
```

**Benchmark Load Generator Container (Pinned to Separate Physical Cores):**

```bash
docker run --rm \
  --name kv-loader \
  --network kv-bench-net \
  --cpuset-cpus="1,3,5,7" \
  --memory="4g" \
  --memory-swap="4g" \
  benchmark-runner:latest --target kv-target:6379

```

## 5. Test Matrix & Workload Variables

### A. Dataset-to-RAM Ratios

1. **In-Memory Working Set (`0.5x` Tier RAM):** e.g., 4 GB dataset on an 8 GB tier. Measures pure CPU efficiency, lock contention, and protocol speed.
2. **Disk Spillover Working Set (`3x-5x` Tier RAM):** e.g., 24 GB-40 GB dataset on an 8 GB tier. Forces block-cache eviction and tests NVMe read/write paths under memory pressure.

### B. Payload Sizes & Data Entropy

- **Small Records (`16 B` key + `128 B` value):** Maximizes operations per second; exposes per-op syscall, mutex, and framing overhead.
- **Medium Records (`32 B` key + `1 KB` value):** Standard JSON/session document profile.
- **Large Records (`32 B` key + `32 KB` value):** Stresses NVMe bandwidth, KV separation (blob storage vs. LSM compaction), and memory allocation.
- **Entropy Modes:** Test both **incompressible random bytes** (worst-case disk I/O) and **50% compressible structured JSON** (tests CPU compression cost vs. I/O reduction).

### C. Key Access Distributions

- **Sequential Write / Read:** Tests append efficiency and B-tree split behavior.
- **Uniform Random:** Baseline equal probability across the entire keyspace.
- **Zipfian Skew (`90/10`):** 90% of operations target 10% of keys. Exposes hot-key lock contention and internal block-cache hit efficiency.
- **Range Scans (`100` and `10,000` contiguous keys):** Tests sorted key locality (LSM/B-tree) versus hash-index fragmentation.

### D. Standardized Workload Profiles (YCSB Core Suite)

| Workload   | Operation Mix                    | Real-World Analog              | Architectural Bottleneck Tested                                                    |
| ---------- | -------------------------------- | ------------------------------ | ---------------------------------------------------------------------------------- |
| **W-Load** | 100% Sequential/Random Insert    | Bulk data ingestion            | Memtable flush speed, WAL throughput, compaction debt buildup                      |
| **W-A**    | 50% Read / 50% Update            | Session store, real-time state | Write amplification, lock contention, B-tree page splits vs. LSM compaction stalls |
| **W-B**    | 95% Read / 5% Update             | User profile lookups           | Hot-key cache hit ratio under light background write dirtying                      |
| **W-D**    | 95% Read / 5% Insert             | IoT telemetry, activity feeds  | Read-latest locality (serving newly inserted keys directly from RAM)               |
| **W-E**    | 95% Range Scan / 5% Insert       | Time-series, threaded feeds    | Iterator overhead, prefix compression, SSTable/page seek latency                   |
| **W-F**    | 50% Read / 50% Read-Modify-Write | Counters, inventory, balances  | Atomic transaction overhead, optimistic/pessimistic locking                        |

### E. Concurrency & Load Pacing

- **Thread Scaling:** Sweep `1`, `4`, `16`, and `64` concurrent client workers.
- **Closed-Loop Saturation:** Workers issue requests back-to-back with zero think time to find maximum raw throughput (`ops/sec` and `MB/s`).
- **Open-Loop Fixed Arrival Rate (Coordinated Omission Prevention):** Workers dispatch requests at fixed target rates (e.g., `25%`, `50%`, `75%`, and `90%` of closed-loop max) using tools such as `NoSQLBench` or `BenchBase` to measure true tail latency when the server stalls.

## 6. Operational Stress & Lifecycle Chaos Tests

Run these targeted tests on **Tier T2 (4 vCPU / 8 GB)** with a **24 GB dataset (`3x` RAM)**:

1. **Compaction / Vacuum Interference:**

- Insert 50M keys, overwrite or delete 80% of the keyspace, and immediately run **Workload B (`95% Read / 5% Update`)** for 30 minutes while background compaction/vacuuming runs. Measure `p99` read latency degradation compared to a clean database.

2. **Crash Recovery & Durability Audit (`SIGKILL`):**

- Execute **Workload A** with `fsync=always` for 5 minutes, then issue `docker kill -s SIGKILL kv-target`.
- Restart the container and measure **Time-to-Ready** (WAL replay and index recovery duration).
- Verify **100% data integrity**: every write acknowledged to the client before `SIGKILL` must be present and uncorrupted.

3. **Connection Churn (Server Mode Only):**

- Maintain 16 persistent worker threads running Workload B while a separate pool opens, executes 1 `GET`, and closes `500 connections/sec`. Measure impact on persistent worker `p99` latency and RSS memory.

## 7. Evaluation Metrics & Ideal Curve Shapes

Record metrics at **1-second intervals** throughout every run to evaluate both summary numbers and time-series stability:

| Metric                                   | Better Direction     | Ideal Time-Series Curve Shape                                   | Failure Mode Revealed by Bad Curves                                                                        |
| ---------------------------------------- | -------------------- | --------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| **Throughput (`ops/sec`, `MB/s`)**       | **Higher**           | **Flat horizontal line**                                        | Deep periodic dips indicate compaction stalls, WAL sync blocking, or global lock stops.                    |
| **Tail Latency (`p99`, `p99.9`, `max`)** | **Lower**            | **Tight band close to `p50**`                                   | Multi-hundred-millisecond spikes indicate GC pauses, buffer pool eviction stalls, or I/O queue saturation. |
| **Memory Footprint (`RSS`)**             | **Lower**            | **Flat plateau under cap**                                      | Violent sawtooth waves indicate heavy allocator/GC churn; steady upward slopes indicate memory leaks.      |
| **Write Amplification (`WA`)**           | **Closer to `1.0x**` | **Steady ratio** (`Disk Bytes Written / Logical Bytes Written`) | High WA (`10x-30x`) accelerates NVMe wear and starves foreground reads of disk bandwidth.                  |
| **Space Amplification (`SA`)**           | **Closer to `1.0x**` | **Returns near `1.0x` after churn**                             | Bloated disk footprint after overwrites/deletes indicates uncollected tombstones or B-tree fragmentation.  |
| **Block Cache Hit Ratio**                | **Higher**           | **Rapid climb to steady plateau**                               | Low hit rates on Zipfian workloads indicate poor cache eviction policies (e.g., LRU scan pollution).       |
| **CPU Utilization (`user` vs `sys`)**    | **Lower per 1k ops** | **High `user`, low `sys` (under 15%)**                          | High `sys` CPU reveals excessive syscalls, mutex futex contention, or context-switching overhead.          |

## 8. Execution Protocol & Clean-State Reset Loop

Automate every `(Mode × Tier × Database × Workload)` combination sequentially using the following lifecycle:

1. **Provision Clean Storage:** Create a fresh Docker named volume (`docker volume create kv_bench_vol`).
2. **Pre-Load Phase:** Populate the target keyspace (`0.5x` or `3x` tier RAM) and wait until initial background compaction/indexing settles.
3. **Warm-Up Window (5 Minutes):** Run the target workload to populate block caches and JIT/branch predictors without recording metrics.
4. **Measurement Window (20-30 Minutes):** Record 1-second time-series telemetry (`docker stats`, `iostat`, `pidstat`, and client HDR latency histograms).
5. **Teardown & Purge:** Stop the database container and delete the named volume (`docker volume rm kv_bench_vol`).
6. **Host Cache & SSD Cooldown (30 Seconds):** Drop Linux VM page caches inside WSL2 (`docker run --rm --privileged alpine sh -c "sync && echo 3 > /proc/sys/vm/drop_caches"`) and pause 30 seconds so the NVMe controller completes internal garbage collection and thermal recovery before starting the next test.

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
