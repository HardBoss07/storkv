<p align="left">
  <img alt="StorKV" src="assets/logo.svg" width="44" height="44" />
</p>

# Changelog

All notable changes to StorKV are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). StorKV uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-03

The first public release. StorKV is an embeddable and network-capable LSM key-value storage engine written in Rust.

### Added

- The `storkv` umbrella crate for `cargo add`, `cargo install`, and `cargo binstall`, which re-exports the SDK and installs all three binaries.
- One-line installers for Linux, macOS, and Windows, with SHA-256 checksum verification.
- Platform wheels for PyPI, npm prebuilds, a multi-platform Maven JAR, and a Windows MSI installer.
- GitHub Pages documentation at `https://storkv.m4tt3o.dev` with hosted install scripts.
- Core storage engine with a shared WAL, prefix-compressed SSTables, Bloom filters, block compression, and a shared block cache.
- Scoped column families with independent durability, retention, and storage modes. Scopes can live on disk, in RAM, or in RAM with a disk WAL and recovery snapshots.
- MVCC snapshot reads and optimistic concurrency control with explicit read-set and write-set validation.
- Conditional writes with `put_if` and merge operators for counters, appends, minimum, maximum, bitwise OR, and bitwise AND.
- TTL and FIFO retention with lazy expiry and expiry-aware leveled compaction.
- Resumable watch streams with a sequence cursor.
- Manual and scheduled compaction with write stalls, rate limits, and retain-by-file-number safety.
- Autonomous backup generations, optional WAL shipping, retention, verification, and point-in-time restore.
- Asynchronous primary-replica WAL streaming with strong, bounded-staleness, and eventual consistency levels.
- Client SDK with a unified pool API, typed collections, retry policy, watch streams, and an opt-in per-scope cache.
- Network transports: native `STORKPRT` over TCP, TLS, mTLS, and Unix domain sockets, HTTP REST, JSON-RPC, WebSocket binary and JSON-RPC, and gRPC.
- Compatibility front ends: Redis RESP2 and RESP3, Memcached ASCII, and the etcd v3 HTTP gateway.
- Foreign function bindings: C ABI (`storkv-ffi`) plus C++, Python, Java, and TypeScript wrappers.
- Operator tools: `storkvctl` for health, integrity, backup, restore, migration, and benchmarks, and `storkv-top` for a live terminal dashboard.
- Configuration presets for edge, cache, etcd sidecar, and production single-node deployments.
- Prometheus and internal metrics, per-scope statistics, level sizes, transport counters, and write latency percentiles.
- Multi-stage container image and multi-arch GHCR publishing.

### Security

- Completed the security audit with all confirmed findings `F-01` through `F-13` resolved and verified.
- Closed hardening items `H-01` through `H-13`, including the yanked `pin-project-lite` update, enforced advisory gates, and the locked metadata CI check.
- Added constant-time admin credential checks, strict UTF-8 FFI validation, symlink-safe backup and restore paths, explicit REST input validation, and etcd lease deadline enforcement.
- Added a replica write guard across the Redis, Memcached, and etcd compatibility listeners.

### Documentation

- Added the quickstart, concepts, operations, reference, and SDK guides.
- Added the security audit report and the launch readiness report.

## [Unreleased]

- No unreleased changes.
