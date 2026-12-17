# Lobby wire protocol (v0)

Reference types: [`packages/protocol`](../packages/protocol/).

## Transport

| Carrier | Status |
| --- | --- |
| **WebSocket** | Required for v0 — `ws(s)://{host}:{port}/v0/ws` |
| QUIC / WebTransport | Same messages, later alternate carrier |

Frames are JSON text messages (binary/CBOR optional later). One WebSocket message = one `Envelope`.

```ts
type Envelope = {
  v: number;       // protocol version for this connection
  id?: string;     // correlate request/response
  message: WireMessage;
};
```

Constant: `WIRE_PATH = "/v0/ws"`, `DEFAULT_TRANSPORT = "websocket"`.

## Version negotiation

1. Client connects and sends `hello` with `maxVersion` (currently `0`).
2. Server replies `hello_ok` with the chosen `version` plus heartbeat/reconnect knobs  
   **or** `hello_err` with `version_unsupported` and `acceptedVersions`.
3. All later envelopes use the agreed `v`.

Incompatible clients must disconnect after `hello_err`. Bump `PROTOCOL_VERSION` only when breaking the contract; additive message fields should stay backward tolerant within v0 when possible.

## Authentication (authn)

**v0: anonymous join codes only.**

| Method | v0 |
| --- | --- |
| `join_code` | Yes — create session (you become host) or join with a code |
| `account` | Reserved; servers reject until implemented |

- **Create:** `session.create` (no join code). Server returns `session` + `joinCode` + `reconnectToken`.
- **Join:** `session.join` with `auth: { method: "join_code", joinCode }`.
- Display name is a label, not an identity proof.

Optional accounts come later without changing the session model; new `AuthnProof` variants can be added behind a version bump or feature flag.

## Authorization (authz)

Roles: `host` | `editor` | `viewer` (see [session.md](./session.md)).

| Action | host | editor | viewer |
| --- | --- | --- | --- |
| `document.read` | ✓ | ✓ | ✓ |
| `document.write` | ✓ | ✓ | ✗ |
| `terminal.read` | ✓ | ✓ | ✓ |
| `terminal.write` | ✓ | ✓ | ✗ |
| `session.manage` | ✓ | ✗ | ✗ |

**Terminals (v0):** host and editors may open/write shared PTYs; viewers observe output only. Server must reject `terminal.input` / `terminal.open` from viewers with `error` / `forbidden`.

`session.manage` covers: end session, kick, rotate join code, change roles, transfer host.

## Heartbeats

After `hello_ok`:

| Knob | Default |
| --- | --- |
| Client ping interval | `HEARTBEAT_INTERVAL_MS` = 15s |
| Pong / activity timeout | `HEARTBEAT_TIMEOUT_MS` = 10s |

- Either side may send `ping`; the other replies `pong` (echo `t` if present).
- Any received message counts as activity.
- On timeout → close socket and attempt reconnect.

## Reconnect

On `session.created` / `session.joined` / `session.resumed` the server issues a `reconnectToken`.

Within `RECONNECT_GRACE_SECS` (default **120s**), client sends:

```json
{ "type": "session.reconnect", "sessionId", "participantId", "reconnectToken" }
```

Success → `session.resumed` with a **new** token (old one invalidated) and the same `ParticipantId`.  
Failure → `error` (`unauthorized` / `not_found`); client must join fresh (new participant).

## Session TTL / idle expiry

| Timer | Default | Meaning |
| --- | --- | --- |
| Idle (no connected peers) | `LOBBY_SESSION_IDLE_SECS` = 3600 | Room closes after sitting empty |
| Max age | `LOBBY_SESSION_MAX_AGE_SECS` = 0 (off) | Optional hard cap from `createdAt` |

When expiry fires, server broadcasts `session.end` with `reason: "idle_expired"` or `"max_age"`, then `closed`.

## Message catalog (v0)

| Type | Direction | Purpose |
| --- | --- | --- |
| `hello` / `hello_ok` / `hello_err` | C↔S | Version + keepalive params |
| `session.create` / `session.created` | C→S / S→C | Host opens room |
| `session.join` / `session.joined` | C→S / S→C | Join via join code |
| `session.reconnect` / `session.resumed` | C→S / S→C | Resume after drop |
| `session.leave` | C→S | Graceful leave |
| `session.end` | C→S or S→C | Host end or server expiry |
| `session.state` | S→C | Full session + workspace snapshot |
| `session.peer_joined` / `peer_left` / `peer_role_changed` | S→C | Roster events |
| `ping` / `pong` | C↔S | Heartbeat |
| `error` | S→C (or C→S later) | `unauthorized`, `forbidden`, … |
| `presence.update` / `state` / `peer` | C→S / S→C | Active file, cursor, selection (see [presence.md](./presence.md)) |
| `sync.update` | C↔S | Incremental Yjs/yrs update (see [sync.md](./sync.md)) |
| `sync.step1` / `sync.step2` | C↔S | State-vector catch-up for late joiners |
| `tree.op` / `tree.conflict` | C↔S / S→C | Directory create/rename/delete/move + visible clashes |
| `terminal.open` / `opened` / `input` / `output` / `resize` / `close` | C↔S | Shared PTYs (see [terminals.md](./terminals.md)) |

## Related docs

- [session.md](./session.md) — room, roles, join code vs id  
- [workspace.md](./workspace.md) — live_mount vs snapshot  
- [presence.md](./presence.md) — join/leave spotlight, cursors, selections  
- [SECURITY.md](../SECURITY.md) — session hygiene
