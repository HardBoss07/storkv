# StorKV Showcase

Run one StorKV server and watch every protocol at the same time.

## Build the image

Build from the repository root:

```bash
docker build -f showcase/Dockerfile -t storkv-showcase .
```

## Run the showcase

```bash
./showcase/run-showcase.sh
```

The script starts a container and opens a `tmux` session with three panes:

- The top-right pane runs `storkv-top` and shows all five storage and
  compaction levels.
- The top-left pane streams the server log.
- The bottom pane runs six checks each burst: HTTP REST, etcd v3, Redis,
  Memcached, native health and compaction, and Prometheus metrics.

The mouse wheel scrolls the pane under the pointer. Press `Ctrl-b [` to enter
copy mode and scroll the server log with the arrow keys or the mouse. Press
`Ctrl-b d` to detach. The script removes the container when it exits.

Every third burst runs a range compaction in the `showcase` scope. Watch the
`L0` section of `storkv-top` to see the merge.

## Ports

| Port | Protocol |
| --- | --- |
| 7878 | Native TCP |
| 8080 | HTTP REST, etcd v3, Prometheus metrics |
| 6379 | Redis RESP |
| 11211 | Memcached ASCII |

The etcd v3 API uses the HTTP listener. Send requests to `/v3/kv/put`,
`/v3/kv/range`, and `/v3/lease/grant`. Scrape `/metrics` for Prometheus.

## Requirements

Docker and tmux. The demo pane uses bash `/dev/tcp`.

## Next Steps / Related Docs

- [Configuration presets](../presets/README.md) start a server from a complete TOML file.
- [Benchmarks](../benchmarks/README.md) measure throughput, latency, and crash recovery.
