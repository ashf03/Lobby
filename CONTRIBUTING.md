# Contributing to Lobby

Thanks for wanting to help build Lobby — real-time collaborative coding that
works across editors, not inside one of them.

This guide covers how we collaborate as a project (issues, PRs, design). For
community behavior, see [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

## Ways to contribute

- **Ideas & design** — session model, protocol, CRDT choices, UX across IDEs
- **Core** — session server, sync, terminals, presence, auth
- **Editor adapters** — VS Code, Vim/Neovim, JetBrains, Emacs, and more
- **Docs** — README clarity, architecture notes, onboarding
- **Bugs** — reproductions, edge cases, conflict scenarios

If you're unsure where to start, open an issue and say what you care about
(protocol, a specific editor, terminals, etc.).

## Ground rules

1. Be kind and assume good intent ([Code of Conduct](CODE_OF_CONDUCT.md)).
2. Prefer small, reviewable changes over large dumps.
3. Discuss big design shifts in an issue *before* a huge PR.
4. Cross-editor correctness beats single-editor polish.
5. Security matters early — shared sessions and terminals are sensitive.

## Development setup

1. Fork and clone the repo
2. Install prerequisites (Bun ≥ 1.1, rustup) — see [docs/tooling.md](docs/tooling.md)
3. `bun install` then `bun run build` / `bun run typecheck`
4. `cargo check` / `cargo test` for the server + sync crates
5. Create a branch: `git checkout -b feat/short-description`

## Pull requests

1. Open an issue first for non-trivial work (or link an existing one).
2. Keep PRs focused: one concern per PR when practical.
3. Include:
   - What changed and why
   - How you tested it
   - Any protocol / API impact across editors
4. Expect review on correctness, edge cases, and cross-editor implications.

### Commit style

Use clear, imperative subjects:

```
Add session join handshake
Fix cursor presence race on reconnect
Docs: clarify shared terminal model
```

## Design principles (so far)

- **Editor-agnostic first** — the protocol is the product; adapters wrap it
- **Realtime, not turn-based** — concurrent edits and terminals are the default
- **Session-scoped** — people join a shared workspace for a stretch of work
- **Local feel** — your editor stays yours; Lobby syncs state, it doesn't replace the IDE
- **Fail visibly** — disconnects, conflicts, and permission errors should be obvious

## Security & secrets

Never commit credentials, session tokens, or private keys. See
[SECURITY.md](SECURITY.md) for vulnerability reporting.

## License

By contributing, you agree that your contributions are licensed under the
[Apache License 2.0](LICENSE), copyright Ash Manvi / Lobby contributors as
applicable.
