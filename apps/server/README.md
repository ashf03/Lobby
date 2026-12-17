# lobby-server

Session server (Rust): rooms, presence relay, document/terminal fan-out.

Self-hostable static binary. Sync via `yrs` (Yjs-compatible). Clients speak the Lobby wire protocol.

## Config

Copy the repo-root [`.env.example`](../../.env.example) to `.env` (gitignored). Variables are read when the server grows past the stub; names are stable:

| Variable | Meaning |
| --- | --- |
| `LOBBY_HOST` / `LOBBY_PORT` | Listen address |
| `LOBBY_LOG_LEVEL` | `error` … `trace` |
| `LOBBY_MAX_SESSIONS` | Cap on concurrent sessions |
| `LOBBY_MAX_PEERS_PER_SESSION` | Cap on peers per session |
| `LOBBY_SESSION_IDLE_SECS` | Idle expiry (seconds; `0` = off) |

Never commit real secrets. Join tokens / TLS material stay in local `.env` or your host’s secret store.

