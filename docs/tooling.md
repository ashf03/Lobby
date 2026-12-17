# Workspace tooling

Two package managers, one repo.

| World | Tool | Covers |
| --- | --- | --- |
| TypeScript | **Bun** workspaces | `packages/protocol`, `packages/client`, `packages/shared`, `editors/vscode`, `editors/neovim/bridge` |
| Rust | **Cargo** workspace | `apps/server`, `packages/sync` (`lobby-sync`) |
| Neovim UI | **Lua** (runtime) | `editors/neovim/lua` — not a Bun package; talks to the bridge over stdio |

JetBrains stays outside these workspaces until that adapter exists.

## Prerequisites

- [Bun](https://bun.sh) **≥ 1.1** (root pins `packageManager` in `package.json`)
- Rust via [`rustup`](https://rustup.rs) (toolchain pinned in `rust-toolchain.toml`)

## Bootstrap (you run these)

```bash
# TypeScript
bun install
bun run build
bun run typecheck
bun run --filter @lobby/client test              # client ↔ server
bun run --filter @lobby/neovim-bridge test       # VS Code client ↔ Neovim bridge

# Rust
cargo check
cargo test
cargo run -p lobby-server
# then: curl -s localhost:7420/health
```

Server details: [self-host.md](./self-host.md).


## Layout notes

- Root `package.json` `workspaces` lists TS packages **explicitly** so `packages/sync` (Rust-only) is not treated as a JS package.
- Root `Cargo.toml` is the Rust workspace; commit `Cargo.lock` once generated.
- Commit `bun.lock` once generated.
- Root scripts (`bun run build`, `bun run typecheck`) recurse into workspace packages via `--filter`.

## CI

[`.github/workflows/ci.yml`](../.github/workflows/ci.yml) is **manual only** (`workflow_dispatch`) so it does not spend Actions minutes on every push/PR.

Run it from GitHub → Actions → CI → **Run workflow** when you want a check.

- **TypeScript:** `bun install --frozen-lockfile`, `typecheck`, `build`
- **Rust:** `fmt --check`, `clippy -D warnings`, `test`, `build`

Commit `bun.lock` and `Cargo.lock` before a manual run (`--frozen-lockfile` needs the Bun lockfile).
