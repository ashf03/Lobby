# Self-host Lobby server

Run your own session relay. **Topology is server-centric**: all peers connect to
this process over WebSocket. There is no P2P, TURN, or STUN in v0 — optional
later if we add media or direct links.

## Prerequisites

- Rust toolchain (see `rust-toolchain.toml`)
- Network reachability from every collaborator to this host (LAN or public IP + TLS proxy)

## Configure

Copy [`.env.example`](../.env.example) to `.env` and adjust:

| Variable | Purpose |
| --- | --- |
| `LOBBY_HOST` / `LOBBY_PORT` | Bind address (default `127.0.0.1:7420`) |
| `LOBBY_LOG_LEVEL` | `error` … `trace` (JSON logs on stdout) |
| `LOBBY_MAX_SESSIONS` | Cap concurrent rooms |
| `LOBBY_MAX_PEERS_PER_SESSION` | Cap peers per room |
| `LOBBY_SESSION_IDLE_SECS` | Empty-room expiry |
| `LOBBY_RECONNECT_GRACE_SECS` | Reconnect token lifetime |
| `LOBBY_RATE_LIMIT_PER_SEC` | Per-connection envelope rate limit |
| `LOBBY_HEARTBEAT_*` | Advertised in `hello_ok` |

Load env however you like (`export $(grep -v '^#' .env | xargs)`, systemd, Docker, …).

## Run

```bash
cargo run -p lobby-server
```

Release:

```bash
cargo build -p lobby-server --release
./target/release/lobby-server
```

## Endpoints

| Path | Role |
| --- | --- |
| `WS /v0/ws` | Lobby wire protocol |
| `GET /health` | Liveness + active session count |
| `GET /metrics` | Basic counters (JSON) |

Clients connect to `ws://{host}:{port}/v0/ws` (or `wss://` behind TLS).

## Protocol bootstrap

1. `hello` → `hello_ok`
2. `session.create` **or** `session.join` with `{ method: "join_code", joinCode }`
3. Relay: `presence.update`, `sync.update`, `tree.op` fan out to other peers
4. `session.leave` / disconnect → reconnect with `session.reconnect` within grace
5. Host `session.end` closes the room for everyone

See [protocol.md](./protocol.md).

## Persistence

MVP rooms are **in-memory**. Restart drops all sessions. A durable store can
implement the same room API later without changing the wire protocol.

## TLS / reverse proxy

Terminate TLS at Caddy, nginx, or a cloud LB; proxy WebSockets to
`lobby-server`. Example Caddy snippet:

```
lobby.example.com {
  reverse_proxy 127.0.0.1:7420
}
```

## Shared terminals

Default `LOBBY_PTY_MODE=local` spawns shells on this machine (cwd from
`session.create` `hostRootPath` or `LOBBY_PTY_CWD`). Read
[terminals.md](./terminals.md) and [sandbox.md](./sandbox.md) before exposing
the server beyond localhost.

## Ops notes

- Structured logs are JSON on stdout (`tracing`); include `session_id` / `conn_id` fields when present.
- Graceful shutdown: SIGINT / SIGTERM drains the HTTP server.
- Idle reaper runs about every 30s using `LOBBY_SESSION_IDLE_SECS` / max age.
- Do not expose an unauthenticated public relay without rate limits and abuse monitoring.
- Never run `LOBBY_PTY_MODE=local` as an open internet relay.
