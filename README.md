# Lobby

**Real-time collaborative coding across any editor.**

VS Code, Vim, JetBrains, Neovim, Emacs — join a session, edit the same files, run commands in shared terminals, and build together live. Your IDE doesn't matter. The session does.

## Why Lobby?

Most collaboration tools lock you into one editor or a browser IDE. Lobby is the opposite: a protocol and session layer that sits under whatever you already use.

- Someone opens a file in VS Code while you edit the same buffer in Vim
- A teammate runs builds and tests in a shared terminal
- Two people write different functions in one file; another watches and reviews live
- Presence, cursors, and edits stay in sync across tools

Same repo. Same session. Different editors. Real collaboration.

## How it works (high level)

```
┌─────────────┐  ┌─────────────┐  ┌─────────────┐
│  VS Code    │  │    Vim      │  │  JetBrains  │
│  extension  │  │  plugin     │  │  plugin     │
└──────┬──────┘  └──────┬──────┘  └──────┬──────┘
       │                │                │
       └────────────────┼────────────────┘
                        │
                 Lobby protocol
                        │
              ┌─────────▼─────────┐
              │  Session server   │
              │  files · CRDT     │
              │  terminals · chat │
              └───────────────────┘
```

1. **Host or join a session** — share a short code or link
2. **Connect your editor** — Lobby keeps buffers and filesystem state aligned
3. **Code together** — concurrent edits, shared terminals, live presence

## Status

Early stage. Architecture and editor adapters are under active design. Contributions and ideas are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

## Repo layout

```
packages/   shared libs — protocol, sync, client SDK
apps/       runnable services — session server
editors/    VS Code, Neovim, JetBrains, …
docs/       architecture & protocol notes
```

Details: [docs/monorepo.md](docs/monorepo.md).

## Docs

| Doc | What it's for |
| --- | --- |
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to help shape Lobby |
| [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Community standards |
| [SECURITY.md](SECURITY.md) | How to report vulnerabilities |
| [SUPPORT.md](SUPPORT.md) | Where to ask for help |
| [docs/monorepo.md](docs/monorepo.md) | Monorepo layout |
| [docs/languages.md](docs/languages.md) | Language choices |
| [docs/tooling.md](docs/tooling.md) | Bun + Cargo bootstrap |
| [docs/session.md](docs/session.md) | Session model (id, join code, roles) |
| [docs/workspace.md](docs/workspace.md) | Workspace model (live mount vs snapshot) |
| [docs/protocol.md](docs/protocol.md) | Wire protocol, auth, heartbeats |
| [docs/presence.md](docs/presence.md) | Presence, cursors, selections |
| [docs/sync.md](docs/sync.md) | CRDT strategy + sync policies |
| [docs/sync-testing.md](docs/sync-testing.md) | Sync fuzz/bench targets |
| [docs/self-host.md](docs/self-host.md) | Run your own session server |
| [docs/topology.md](docs/topology.md) | Server-centric relay (no P2P v0) |
| [docs/terminals.md](docs/terminals.md) | Shared PTYs, roles, multi-writer |
| [docs/sandbox.md](docs/sandbox.md) | Terminal sandbox guidance |

## License

Copyright 2026 Ash Manvi.

Licensed under the [Apache License 2.0](LICENSE).
