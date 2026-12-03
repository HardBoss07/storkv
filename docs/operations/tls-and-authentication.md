<p align="left">
  <img alt="StorKV" src="../../assets/logo.svg" width="44" height="44" />
</p>

# TLS and authentication

`storkvd` protects the native listener with TLS. It protects administrative routes with a token and listener rules. This page shows both controls.

Read [Configuration](configuration.md) for every server flag.

## Native server TLS

Pass a PEM certificate and a PEM private key to start TLS on the native TCP listener:

```bash
./target/release/storkvd \
  --data-dir ./data/storkv \
  --listen 0.0.0.0:7878 \
  --tls-cert /etc/storkv/server.crt \
  --tls-key /etc/storkv/server.key
```

You must pass both flags. Startup fails when only one flag is set. The server reads the certificate chain and one private key. It also checks that the certificate and the key form a valid server identity.

The server sets the ALPN protocol to `storkv`. TLS applies to the native TCP listener only. The HTTP, WebSocket, gRPC, Redis, and Memcached listeners stay plaintext.

## Native client TLS

A Rust client connects to the TLS listener with a `storkvs://` URI:

```bash
STORKV_CA_FILE=/etc/storkv/ca.pem ./target/release/storkvctl health \
  --sock storkvs://127.0.0.1:7878
```

The client uses these trust rules:

1. Set `STORKV_CA_FILE` to a PEM file to trust a private or self-signed CA. The client reads every certificate in the file.
2. Without the variable, the client loads the operating-system root store.
3. When the system root store is empty, the client uses the bundled `webpki-roots` bundle.

The client validates the server name against the certificate. A minimal container must pass `STORKV_CA_FILE` for a private CA, because it may have no system CA bundle.

The `https://` and `wss://` URI schemes still use the plaintext HTTP and WebSocket backends. Put a TLS proxy in front of those listeners when you need encryption. Read [Connection URIs](../getting-started/connection-uris.md) for every scheme.

## Mutual TLS is a library API only

The `storkv-server` crate exports two mutual-TLS functions:

- `load_mtls_server_config` loads a server configuration that requires a client certificate.
- `load_mtls_acceptor` returns a `TlsAcceptor` for that configuration.

Both functions take a client CA file and build a `WebPkiClientVerifier`. The ALPN protocol is still `storkv`.

`storkvd` has no client CA flag. The daemon cannot enforce mutual TLS today. A program that embeds the server crate can call `load_mtls_acceptor` and pass the result to `Server::run_tls_listener`.

## Admin token

The admin token is one shared secret. Start the daemon with one of these options:

```bash
--admin-token local-secret
--admin-token-file /etc/storkv/admin.token
STORKV_ADMIN_TOKEN=local-secret
```

The token file must contain one line. Prefer the file or the environment variable. Process arguments are visible to other users.

An HTTP, WebSocket, or gRPC client presents the token in one of these headers:

```bash
-H "x-storkv-admin-token: $STORKV_ADMIN_TOKEN"
-H "authorization: Bearer $STORKV_ADMIN_TOKEN"
```

The server compares the two tokens in constant time. A denied request returns wire error `Unauthorized`, which maps to HTTP 403.

The native TCP listener has no token header. An admin request on the native listener must come from the admin listener (`--admin-sock`) or from a connection that runs an `AuthenticateAdmin` handshake with the token. Native clients such as `storkvctl` and `storkv-top` perform the handshake when you pass `--admin-token`.

## Strict admin rules

`--strict-admin` rejects an admin-only request unless the request has one of these grants:

1. The connection is an admin listener.
2. The request carries the matching admin token.

The related flags mark a whole listener as admin:

| Flag           | Effect                                    |
| :------------- | :---------------------------------------- |
| `--http-admin` | Treat every HTTP connection as admin      |
| `--ws-admin`   | Treat every WebSocket connection as admin |
| `--grpc-admin` | Treat every gRPC connection as admin      |

Use a dedicated listener for admin traffic. Do not expose that listener to untrusted clients.

The admin-only request set includes checkpoint, compaction, backup, snapshot, backup verification, backup listing, and scope drop. Read [HTTP and RPC API](../reference/http-and-rpc-api.md#admin-policy) for the route list.

## Redis password

Set a password for the Redis RESP listener:

```bash
--redis-password change-me
```

When `--redis-password` is absent or empty, the server uses the admin token as the Redis password. When both are absent, the listener accepts every connection without authentication. A Redis client authenticates with `AUTH <password>`. The `default` user name is also accepted. Startup rejects an empty inline admin token.

A Redis `FLUSHDB` or `FLUSHALL` command needs an admin connection under `--strict-admin`.

## Scope guardrails

The `[[scopes]]` table in `storkv.toml` sets TTL bounds for one scope:

```toml
[[scopes]]
  name = "sessions"
  retention = "ttl"
  default_ttl_ms = 3600000
  min_ttl_ms = 1000
  max_ttl_ms = 86400000
  allow_permanent = false
  active_ttl_tracking = true
```

| Field                 | Default | Rule                                            |
| :-------------------- | :------ | :---------------------------------------------- |
| `min_ttl_ms`          | none    | Reject a shorter TTL. Must be greater than zero |
| `max_ttl_ms`          | none    | Reject a longer TTL. Must be greater than zero  |
| `allow_permanent`     | `true`  | When `false`, reject a write without an expiry  |
| `active_ttl_tracking` | `false` | Track deadlines and emit expiry events          |

A write that breaks a guardrail fails with `invalid_ttl`. The server rejects a negative bound, a zero bound, a `min_ttl_ms` above `max_ttl_ms`, and a `default_ttl_ms` outside the bounds.

The scope options store `default_ttl_ms`. It is not applied to a write that omits a TTL. Read [Watches and TTL](../concepts/watches-and-ttl.md#ttl-edge-cases).

## Related guides

- [Configuration](configuration.md)
- [Connection URIs](../getting-started/connection-uris.md)
- [Transports](../guides/transports.md)
- [HTTP and RPC API](../reference/http-and-rpc-api.md)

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
