# Presence

Presence is the live “who is editing what” layer: display name, active file,
cursor, and selection. It is separate from the session roster, but tied to the
same `ParticipantId`.

## Join / leave

| Event | Message | Presence effect |
| --- | --- | --- |
| Peer joins | `session.peer_joined` | Server assigns `color`, creates empty `Presence`, broadcasts `presence.peer` |
| You join / resume | `session.joined` / `resumed` / `created` | Server sends `presence.state` with all peers |
| Peer leaves | `session.peer_left` | Drop their presence locally; no further `presence.peer` for them |
| Disconnect (grace) | — | Presence retained until reconnect grace ends or they leave |

Roster membership is authoritative on session messages. Presence never adds a
peer who is not in `session.participants`.

## Fields

| Field | Meaning |
| --- | --- |
| `displayName` | UI label (also on `Participant`; updatable via presence patch) |
| `activePath` | Focused `WorkspacePath`, or `null` |
| `cursor` | Caret in a file (`path` + UTF-16 `offset`, optional line/col) |
| `selection` | Range in one file (`anchorOffset` / `headOffset`); collapsed = caret |
| `color` | Server-assigned `#RRGGBB`, stable for that participant in the session |
| `updatedAt` | Last presence change (ISO-8601) |

Offsets are **UTF-16 code units** from the start of the document (same indexing
model as JavaScript strings and VS Code). Line/column are optional hints for UI.

## Wire messages

| Type | Who | Purpose |
| --- | --- | --- |
| `presence.update` | Client → server | Partial `PresencePatch` for **self** only |
| `presence.state` | Server → client | Full list of `Presence` |
| `presence.peer` | Server → client | One peer’s full `Presence` after a change |

Clients must not send presence for other participants; server rejects with
`forbidden` / `unauthorized`.

### Patch rules

- Omitted patch fields → leave unchanged.
- `null` for `activePath` / `cursor` / `selection` → clear that field.
- If `activePath` changes, clients should clear or recompute caret fields for the new file.
- High-frequency cursor moves may be coalesced by the client (e.g. rAF / 50ms) before `presence.update`; server may coalesce broadcasts under load.

## Authz

Everyone in the session may publish their own presence and see everyone else’s
(including viewers). Presence does not grant document write access.

## Reference types

[`packages/protocol/src/presence.ts`](../packages/protocol/src/presence.ts)
