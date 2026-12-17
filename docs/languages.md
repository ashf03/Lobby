# Language choices

## Decision: Rust + TypeScript

| Layer | Language | Notes |
| --- | --- | --- |
| `apps/server` | **Rust** | Session relay, WebSockets, PTYs, fan-out; static self-host binary |
| `packages/sync` (server-side) | **Rust (`yrs`)** | Yjs-compatible CRDT on the relay |
| `packages/protocol` | **TypeScript** (+ schema export) | Reference types; JSON Schema / docs for other langs |
| `packages/client` | **TypeScript (Yjs)** | Session SDK for VS Code and any TS consumer |
| `packages/shared` | **TypeScript** | Small TS-side helpers only |
| `editors/vscode` | **TypeScript** | Native |
| `editors/neovim` | **Lua** + **Bun/Node bridge** | Lua binds buffers/UI; `@lobby/neovim-bridge` runs `@lobby/client` (Yjs) over stdio |
| `editors/jetbrains` | **Kotlin** | Speaks the wire protocol (helper OK later) |

**Boundary:** clients and server meet on the **wire protocol**. Yjs on TS clients ↔ `yrs` on the Rust server. Do not FFI Rust into the VS Code extension unless there is a proven need — keep the split at the network.

**Rule:** non-TS editors do not need to reimplement Yjs in-process. They implement the protocol **or** call a small helper (Neovim uses the TS bridge so CRDT updates stay compatible with VS Code). TS + Yjs is the reference *client*; Rust + `yrs` is the reference *server*.

---

## Stack comparison (locked)

| | A. TS everywhere | **B. Rust server + TS client ✓** | C. Go server + TS client |
| --- | --- | --- | --- |
| Server | Node/Bun + TS | Rust (`yrs`, tokio/axum or equivalent) | Go WebSocket relay |
| Sync / CRDT | Yjs native | yrs ↔ Yjs compatible | Opaque Yjs blobs |
| Client SDK | TS | TS (Yjs) | TS (Yjs) |
| Static binary | No | Yes | Yes |
| Day-1 cost | Lowest | Two toolchains (Cargo + Bun) | Split brain on sync |
| Why we picked it | Fastest MVP | Best fit for Lobby’s relay + self-host story | Weaker CRDT story than Rust |

Go is fine as a dumb relay; Rust wins when the server participates in sync correctness and we want one solid self-host binary. Pure TS remains a valid prototype path but is **not** the project default.
