# Workspace model

A **workspace** is the file tree a session collaborates on. Every session has
exactly one. Peers edit logical paths under a single root; they do not need the
host’s absolute disk path.

## Decision

| Mode | Meaning | MVP? |
| --- | --- | --- |
| **`live_mount`** (default) | Root is a real directory on the **host**. Sync keeps peers aligned with that tree. Shared terminals run on the host against the same files. | **Yes** |
| **`snapshot`** | Tree is a capture/copy detached from live host disk (ephemeral or sandboxed). | Later |

**Lobby defaults to `live_mount`.** Shared terminals and “code on my project” only make sense if the room is tied to the host’s real files. Snapshot mode stays in the type system for a future sandboxed/cloud room, not for v0.

## Comparison (why not snapshot-first)

| | Live mount | Snapshot |
| --- | --- | --- |
| Source of truth | Host directory | Session copy |
| Shared terminals | Natural (same FS) | Needs a separate execution environment |
| Host sees edits | On disk as peers type (via sync) | Only if explicitly flushed back |
| Risk | Peers can change real project files (roles matter) | Safer isolation; weaker “my repo” feel |
| Fits Lobby pitch | Yes | Nice extra later |

## Shape

| Field | Meaning |
| --- | --- |
| `id` | Workspace id (typically 1:1 with the session) |
| `mode` | `live_mount` \| `snapshot` |
| `hostRootPath` | Host-only absolute path; **not** sent as authority from non-host peers |
| `ignoreGlobs` | Paths skipped by sync (e.g. `.git`, `node_modules`, `target`) |
| `attachedAt` | When the workspace was bound |

### Paths

- **On the wire / in editors:** `WorkspacePath` — relative to root, `/` separators (`src/app.ts`).
- **On the host only:** `HostPath` — absolute path to the mounted directory.

Clients map `WorkspacePath` ↔ local buffers; only the host agent maps them onto `hostRootPath`.

## Relationship to session

```
Session
  └── Workspace (one)
        ├── mode: live_mount (default)
        ├── host root (host-local)
        └── ignore globs
```

Roles from the [session model](./session.md) still gate who can write files; the workspace model only defines **what tree** they write into.

## Reference types

TypeScript: [`packages/protocol/src/workspace.ts`](../packages/protocol/src/workspace.ts)
