# Network topology

## Decision (v0)

**Server-centric pure relay.** Every editor opens one WebSocket to `lobby-server`.
The server owns rooms, authz, presence fan-out, and sync fan-out.

| Option | v0 |
| --- | --- |
| Server relay (WebSocket) | **Yes — required** |
| P2P / peer data channels | No |
| TURN / STUN | No |

## Why

- Matches join-code sessions and host `live_mount` without hole-punching
- One place for rate limits, max peers, reconnect tokens, and audit-friendly logs
- Cross-editor clients only need a WebSocket stack
- Shared terminals (Phase 4) naturally terminate on the host/server path

TURN/STUN or partial P2P can be revisited for media or bandwidth offload; they
are not part of the document-sync path today.

Self-host: [self-host.md](./self-host.md).
