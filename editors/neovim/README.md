# Lobby for Neovim

Second editor adapter — same Lobby sessions as VS Code (Yjs over the wire).

Neovim UI is **Lua**. CRDT/session logic runs in a small **Bun/Node bridge**
(`@lobby/neovim-bridge`) that wraps `@lobby/client`, so updates stay compatible
with the VS Code extension.

## Setup

From the repo root:

```bash
bun install
bun run --filter @lobby/neovim-bridge build
```

Add this plugin (repo path or your pack manager). With [lazy.nvim](https://github.com/folke/lazy.nvim):

```lua
{
  dir = "/absolute/path/to/lobby/editors/neovim",
  name = "lobby",
  config = function()
    require("lobby").setup({
      -- server_url = "ws://127.0.0.1:7420/v0/ws",
      -- display_name = "you",
    })
  end,
}
```

Or packpath:

```vim
set runtimepath^=/absolute/path/to/lobby/editors/neovim
```

Requires `bun` or `node` on `PATH`. Start `lobby-server` first.

## Commands

| Command | Action |
| --- | --- |
| `:LobbyStart` | Host a session (cwd = workspace root) |
| `:LobbyJoin [CODE]` | Join by code |
| `:LobbyLeave` | Leave |
| `:LobbyCopyCode` | Copy join code |
| `:LobbyTerminal` | Open shared PTY buffer |
| `:LobbyStatus` | Show status |

Status string is also in `g:lobby_status` / `g:lobby_join_code` (add to your statusline if you want).

## Cross-editor check (VS Code ↔ Neovim)

**Automated** (spawns `lobby-server`, drives `@lobby/client` as VS Code + the Neovim bridge over stdio):

```bash
bun run --filter @lobby/neovim-bridge test
```

**Manual**

1. Run `lobby-server`.
2. VS Code: **Lobby: Start Session** (or Neovim `:LobbyStart`).
3. Other editor: join with the code.
4. Open the **same relative path** in both; type — text and remote name tags should follow.
5. `:LobbyTerminal` / **Lobby: Open Shared Terminal** for a shared shell.

## Layout

```
editors/neovim/
├── plugin/lobby.lua      # :Lobby* commands
├── lua/lobby/            # session, sync, presence, terminal
└── bridge/               # @lobby/neovim-bridge (stdio JSON-lines)
```
