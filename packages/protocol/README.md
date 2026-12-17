# @lobby/protocol

Wire protocol: message types, schemas, and versioning.

No networking. No CRDT. Just the contract apps and editors agree on.

## Current surface

| Area | Module |
| --- | --- |
| Version | `version.ts` — `PROTOCOL_VERSION` |
| Session | `session.ts` |
| Workspace | `workspace.ts` |
| Transport | `transport.ts` — WebSocket path |
| Authn / authz | `auth.ts` |
| Heartbeat / reconnect / TTL | `keepalive.ts` |
| Presence | `presence.ts` — active file, cursor, selection |
| Sync / CRDT | `sync.ts` — Yjs/yrs stack, `docId` ↔ path |
| Messages | `messages.ts` — `Envelope`, `WireMessage` |

Spec: [`docs/protocol.md`](../../docs/protocol.md), [`docs/presence.md`](../../docs/presence.md).
