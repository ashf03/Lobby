# Sync / CRDT strategy

## Decision (stack)

| Choice | Detail |
| --- | --- |
| Approach | **CRDT**, not OT |
| Client library | **[Yjs](https://docs.yjs.dev/)** |
| Server library | **[yrs](https://docs.rs/yrs)** (Yjs-compatible Rust) |
| Custom CRDT / Automerge | **No** for v0 |

Updates on the wire are opaque Yjs update blobs (`sync.update`), applied by Yjs on TS clients and `yrs` on the Rust server.

## Why CRDT over OT

| | CRDT (Yjs) | OT |
| --- | --- | --- |
| Concurrent edits | Merge without a single transform center | Needs careful transform + often a central authority |
| Late joiners | State vector / encoded state | Replay or snapshot schemes get heavy |
| Multi-peer + reconnect | Natural fit for Lobby sessions | Harder under flaky connections |
| Ecosystem | Yjs + yrs + editor bindings | Fewer cross-language options |

## Topology

**Server holds `yrs` docs** and fans out updates (not dumb byte mirror only):

```
VS Code (Yjs) ──┐
Neovim helper ──┼── sync.* ──► lobby-server (yrs)
JetBrains ──────┘                ├── apply + keep in-memory (v0)
                                 └── fan-out + catch-up
```

---

## Per-file document sync

| Rule | Detail |
| --- | --- |
| Unit of sync | One Y.Doc / `yrs` Doc **per text file** |
| `docId` | = `WorkspacePath` (e.g. `src/main.ts`) |
| Concurrent edits | Normal Yjs merge; no file-level locks for text |
| Who may write | Session authz (`document.write`) — viewers do not emit updates |
| Host disk | `live_mount`: server/host agent applies merged text to the host file (implementation detail of the host bridge) |

Flow: local edit → Yjs update → `sync.update` → server `yrs` apply → fan-out → peers apply → buffers update.

---

## Binary / large-file policy

| Class | Policy (v0) |
| --- | --- |
| **Binary** (by extension / null bytes / non-UTF8 sample) | **Skip** — not put in a Y.Doc; listed in tree as `sync: "skip"` |
| **Large text** (> `LOBBY_SYNC_MAX_FILE_BYTES`, default **1 MiB**) | **Lock** — host content is source of truth; non-host peers get read-only buffer or open-locally hint; no CRDT |
| **Chunked binary transfer** | **Not in v0** — revisit after M4 |

Skipped/locked files still appear in the directory tree (name, size, reason). Editors must not pretend they are collaborative.

Constants: see `packages/protocol` + `.env.example`.

---

## Directory tree sync

Tree metadata is a **separate** CRDT doc with well-known id `docId = "."` (session workspace tree), not one doc per directory.

| Op | Meaning |
| --- | --- |
| `create` | Add file or directory node |
| `delete` | Remove node (files drop their text doc) |
| `rename` / `move` | Change path; text `docId` remaps with the path |

Wire: `tree.op` messages (see protocol) that mutate the tree doc; server applies and broadcasts. Host `live_mount` mirrors ops onto the real filesystem via the host agent.

Ignore globs (`DEFAULT_WORKSPACE_IGNORE_GLOBS`) never enter the tree.

---

## Tree conflict visibility

CRDT merge can yield surprising trees (e.g. both sides create different files at the same path, or rename cycles). Lobby **surfaces** conflicts instead of hiding them:

| Event | When |
| --- | --- |
| `tree.conflict` | Server detects same-path clash, type mismatch (file vs dir), or lost update after concurrent rename/delete |

Payload includes `path`, `reason`, and participant ids involved when known. Clients should show a non-blocking warning (and optionally offer “keep local name” / “accept remote”). Text docs do not use this channel — Yjs merge is enough there.

---

## Undo / redo

| Choice | Detail |
| --- | --- |
| **v0** | **Local-only** undo/redo (`Y.UndoManager` / editor native undo scoped to local ops) |
| Shared undo stack | **No** — undoing peer keystrokes as a global stack is confusing cross-editor |

Redo is local the same way. Clearing a peer’s text by “undo” only affects edits this client originated in the Yjs sense.

---

## Snapshot + incremental (late joiners)

Yjs-compatible catch-up:

1. Joiner sends `sync.step1` with state vector for a `docId` (or `"."` for tree).
2. Server replies `sync.step2` with encoded update from that vector (or full state if unknown).
3. After catch-up, joiner both sends and receives incremental `sync.update`.

On `session.joined` / `session.resumed`, clients should run step1/step2 for the tree doc and for each file they open (lazy). Eager full-workspace snapshot is optional and capped by file policy.

---

## Bandwidth / debounce

| Layer | Strategy |
| --- | --- |
| Typing (CRDT) | Coalesce outbound Yjs flushes ~**16–50ms** (one animation frame / short timer); never block inbound apply |
| Presence cursors | Already coalesce (~50ms / rAF) — see [presence.md](./presence.md) |
| Server fan-out | Forward updates immediately after `yrs` apply; no artificial delay |
| Backpressure | If a peer is slow, server may drop **presence** coalescing first; must not drop sync updates (disconnect / lag warning instead) |
| Max message | Reject `sync.update` above `LOBBY_SYNC_MAX_UPDATE_BYTES` (default 512 KiB) |

---

## Fuzz / property tests (plan)

Owned by `lobby-sync` (+ TS mirrors where useful). Scenarios to encode as property/fuzz tests when the engine exists:

1. Two peers insert at same offset → convergent document
2. Interleaved insert/delete across 3 peers → byte-identical text on all
3. Peer offline, edits, reconnect + step1/step2 → convergence
4. Concurrent rename vs delete of same path → conflict event or deterministic tree
5. Concurrent create at same path → `tree.conflict` or single survivor + notice
6. Viewer emitting `sync.update` → rejected (`forbidden`)
7. Large file over threshold → never enters CRDT map

Until implemented, checklist lives in [sync-testing.md](./sync-testing.md).

---

## Benchmarks / latency targets

Lab setup: N peers, one text file, LAN or localhost through `lobby-server`.

| Metric | Target (v0 stretch) |
| --- | --- |
| End-to-end keystroke visibility (origin → peer apply), N≤8, localhost | **p95 ≤ 80ms** |
| Same, N≤16 | **p95 ≤ 150ms** |
| Catch-up for 1 MiB text doc (under max) cold join | **p95 ≤ 500ms** localhost |
| Server CPU | Document in bench notes; no hard gate yet |

Bench harness to live under `packages/sync/benches/` (Rust) once `yrs` wiring exists. Record methodology in sync-testing.md.

---

## Wire summary

| Message | Role |
| --- | --- |
| `sync.update` | Incremental Yjs/yrs update for a `docId` |
| `sync.step1` / `sync.step2` | State-vector catch-up |
| `tree.op` | create / delete / rename / move |
| `tree.conflict` | Visible tree clash |

Types: `packages/protocol` (`sync.ts`, `messages.ts`).

## Reference

- [languages.md](./languages.md) · [workspace.md](./workspace.md) · [protocol.md](./protocol.md) · [sync-testing.md](./sync-testing.md)
