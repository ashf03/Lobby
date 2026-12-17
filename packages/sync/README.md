# sync

Collaborative sync engine — per-file documents and directory tree ops.

- **Server:** Rust + `yrs` (lives with or next to `apps/server`)
- **Client:** TypeScript + Yjs (via `packages/client`)

Editor adapters never talk to sync internals directly — only through the client SDK or wire protocol.
