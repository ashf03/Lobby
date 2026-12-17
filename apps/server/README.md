# lobby-server

Session server (Rust): rooms, presence relay, document/terminal fan-out.

Self-hostable. Sync: **yrs** apply + step1/step2 catch-up per room; tree ops with conflict events.
Topology: **server-centric** WebSocket relay (no P2P/TURN in v0).

## Run

```bash
cargo run -p lobby-server
```

See [docs/self-host.md](../../docs/self-host.md).

## Config

Copy the repo-root [`.env.example`](../../.env.example) to `.env` (gitignored).

| Variable | Meaning |
| --- | --- |
| `LOBBY_HOST` / `LOBBY_PORT` | Listen address |
| `LOBBY_LOG_LEVEL` | `error` … `trace` (JSON logs) |
| `LOBBY_MAX_SESSIONS` | Cap on concurrent sessions |
| `LOBBY_MAX_PEERS_PER_SESSION` | Cap on peers per session |
| `LOBBY_RATE_LIMIT_PER_SEC` | Per-connection message rate |
| `LOBBY_SESSION_IDLE_SECS` | Idle expiry (seconds; `0` = off) |
| `LOBBY_SESSION_MAX_AGE_SECS` | Max age from creation (`0` = off) |
| `LOBBY_RECONNECT_GRACE_SECS` | Reconnect token lifetime |
| `LOBBY_HEARTBEAT_*` | Advertised to clients in `hello_ok` |

## Endpoints

- `WS /v0/ws` — protocol
- `GET /health` — liveness
- `GET /metrics` — counters

Never commit real secrets. Join tokens stay in memory for the process lifetime.
