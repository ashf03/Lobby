# Session model

A **session** is a temporary room where people collaborate on one workspace:
same files, presence, shared terminals. Editors connect as participants; the
server owns the room state. The file tree itself is the [workspace model](./workspace.md)
(default: live mount of the host’s project directory).

## Entities

| Field | Type | Meaning |
| --- | --- | --- |
| `id` | `SessionId` | Stable opaque id for the room (not shared with humans) |
| `joinCode` | `JoinCode` | Short code people share to join; host can rotate it |
| `hostId` | `ParticipantId` | Current host; always in `participants` |
| `participants` | `Participant[]` | Everyone currently in the session |
| `state` | `active \| ending \| closed` | Lifecycle |
| `createdAt` | ISO-8601 | When the room was created |

### Participant

| Field | Meaning |
| --- | --- |
| `id` | Opaque id for this peer in the session |
| `displayName` | UI label (not unique) |
| `role` | `host` \| `editor` \| `viewer` |
| `joinedAt` | When they joined |

## Roles

| Role | Edit files | Terminal read | Terminal write | Manage session\* |
| --- | --- | --- | --- | --- |
| `host` | yes | yes | yes | yes |
| `editor` | yes | yes | yes | no |
| `viewer` | no | yes | no | no |

\*Manage = kick, rotate join code, transfer host, end session, change roles.

Full authz + wire messages: [protocol.md](./protocol.md).

- Creating a session makes you `host`.
- Joining via join code defaults to `editor` (`DEFAULT_JOIN_ROLE`).
- There is exactly one host at a time; transfer moves `hostId` and roles.

## Join code vs session id

- **`joinCode`** — human path in (“got a Lobby code?”). Short, rotatable, revocable.
- **`id`** — machine path (reconnect, logs, metrics). Stable for the life of the room.

Rotating the join code does not change `id` or kick current participants; it only
invalidates the old code for *new* joins.

## Lifecycle

```
create → active → ending → closed
```

- `active` — joins and collaboration allowed (subject to role)
- `ending` — host ended (or idle expiry started); drain connections
- `closed` — gone; reconnect requires a new session

Idle expiry uses `LOBBY_SESSION_IDLE_SECS` from `.env.example` (enforcement later).

## Reference types

TypeScript source of truth: [`packages/protocol/src/session.ts`](../packages/protocol/src/session.ts)

Rust server should mirror these fields when rooms are implemented; the wire
schema will reference the same names.
