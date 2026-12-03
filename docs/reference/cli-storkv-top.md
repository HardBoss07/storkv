<p align="left">
  <img alt="StorKV" src="../../assets/logo.svg" width="44" height="44" />
</p>

# storkv-top reference

`storkv-top` is a terminal dashboard. It polls one running `storkvd` node and renders live telemetry, storage layout, WAL counters, backup state, and per-scope metrics.

## Flags

| Flag            | Default              | Meaning                                |
| :-------------- | :------------------- | :------------------------------------- |
| `--interval-ms` | `1000`               | Delay between polls, in ms             |
| `--sock`        | `127.0.0.1:7878`     | Native address of the server           |
| `--admin-token` | `STORKV_ADMIN_TOKEN` | Shared admin token for the connection  |

`--sock` accepts any URI that `AsyncClient::connect_uri` accepts, including `storkvs://`. When `--admin-token` is set, the dashboard presents the token with an admin handshake on the native connection before it sends any request. A strict-admin server then returns the admin statistics. When the flag and the environment variable are absent, the dashboard sends no token.

```bash
./target/release/storkv-top --sock 127.0.0.1:7878 --interval-ms 500 \
  --admin-token local-secret
```

## Panels

The dashboard has five panels:

| Panel                    | Content                                                  |
| :----------------------- | :------------------------------------------------------- |
| Write/Read Amplification | Total writes, total reads, and the write to read ratio   |
| L0..L6 SSTable Levels    | File count and size for each level `L0` to `L6`          |
| WAL / Fsyncs             | Fsync count, fsync p99 latency, compactions, conflicts   |
| Backup                   | State, last sequence, completed counts, root, last error |
| Per-Scope Metrics        | Writes, reads, and SST count for each scope              |

The fsync latency shows `n/a` when the server has no samples. The scope panel shows a hint when the server returns no scope metrics.

## Refresh behavior

Each poll opens one connection and sends three requests in order: telemetry, admin statistics, and backup status. The render uses the result only when all three requests succeed.

When a poll fails, the dashboard keeps the last good snapshot and shows it again on the next frame. A long outage therefore shows stale values, not an error banner. Restart the dashboard to clear a stale snapshot.

The poll runs, then the loop waits up to `--interval-ms` for a key. A short interval increases load on the server.

## Exit

Press `q` or `Q` to exit. The program restores the terminal and the cursor before it returns. A forced kill can leave the terminal in raw mode. Run `reset` to repair the terminal.

`storkv-top` requires an interactive terminal. When standard output is not a terminal, the program exits with a clear error instead of entering raw mode. Set `NO_COLOR=1` to disable color in the startup banner and shutdown summary.

Read [Observability](../operations/observability.md) for the metric sources and the internal metrics endpoint.

## Related guides

- [Observability](../operations/observability.md)
- [storkvctl reference](cli-storkvctl.md)
- [Configuration](../operations/configuration.md)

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
