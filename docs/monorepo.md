# Monorepo layout

```
lobby/
├── packages/          # Shared libraries (imported by apps + editors)
│   ├── protocol/      # Wire types, message schemas, version negotiation
│   ├── sync/          # CRDT / document + tree sync engine
│   ├── client/        # Session client SDK (connect, presence, buffers, terminals)
│   └── shared/        # Tiny cross-cutting utils (ids, result types, logging hooks)
├── apps/              # Runnable services (not editor plugins)
│   └── server/        # Session server / relay
├── editors/           # One adapter per editor — thin wrappers over packages/client
│   ├── vscode/
│   ├── neovim/        # second adapter target (prove cross-editor)
│   └── jetbrains/     # later
└── docs/              # Architecture, protocol, self-host, adapter guide
```

## Rules of thumb

| Put it in… | When… |
| --- | --- |
| `packages/*` | Code is reused by more than one app or editor |
| `apps/*` | It is a process you start (server, workers, demos) |
| `editors/*` | It is an IDE/plugin packaging surface |
| `docs/` | Humans need to read it; not runtime code |

## Why this split

- **Protocol ≠ client ≠ server** — adapters must not invent wire formats; they speak `packages/protocol` via `packages/client`.
- **Editors stay thin** — VS Code / Neovim / JetBrains only bind local buffers, UI, and PTYs to the SDK.
- **Sync is isolated** — CRDT experiments live in `packages/sync` without dragging editor APIs along.
- **Server is an app** — deployable binary/service, not a library that editors import.

## Languages

**Rust** for `apps/server` and server-side sync (`yrs`). **TypeScript** for protocol, client SDK (Yjs), VS Code, and the Neovim bridge. Neovim UI = Lua; JetBrains = Kotlin.

Full comparison + rationale: [languages.md](./languages.md).

## Workspace tooling

- **Bun** workspaces — TS packages + VS Code extension (see root `package.json`)
- **Cargo** — `apps/server` + `packages/sync` (see root `Cargo.toml`)

How to bootstrap: [tooling.md](./tooling.md).
