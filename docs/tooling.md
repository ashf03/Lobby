# Workspace tooling

Two package managers, one repo.

| World | Tool | Covers |
| --- | --- | --- |
| TypeScript | **Bun** workspaces | `packages/protocol`, `packages/client`, `packages/shared`, `editors/vscode` |
| Rust | **Cargo** workspace | `apps/server`, `packages/sync` (`lobby-sync`) |

Neovim and JetBrains stay outside both workspaces until those adapters exist.

## Prerequisites

- [Bun](https://bun.sh) **≥ 1.1** (root pins `packageManager` in `package.json`)
- Rust via [`rustup`](https://rustup.rs) (toolchain pinned in `rust-toolchain.toml`)

## Bootstrap (you run these)

```bash
# TypeScript
bun install
bun run build
bun run typecheck

# Rust
cargo check
cargo test
cargo run -p lobby-server
```

## Layout notes

- Root `package.json` `workspaces` lists TS packages **explicitly** so `packages/sync` (Rust-only) is not treated as a JS package.
- Root `Cargo.toml` is the Rust workspace; commit `Cargo.lock` once generated.
- Commit `bun.lock` once generated.
- Root scripts (`bun run build`, `bun run typecheck`) recurse into workspace packages via `--filter`.

## CI

Pull requests and pushes to `main` run [`.github/workflows/ci.yml`](../.github/workflows/ci.yml):

- **TypeScript:** `bun install --frozen-lockfile`, `typecheck`, `build`
- **Rust:** `fmt --check`, `clippy -D warnings`, `test`, `build`

Generate and commit `bun.lock` and `Cargo.lock` before relying on CI (`--frozen-lockfile` needs the Bun lockfile).
