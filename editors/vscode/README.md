# Lobby for VS Code

Start or join a Lobby session from the Command Palette.

## Commands

| Command | Action |
| --- | --- |
| **Lobby: Start Session** | Create a session for the open folder; copies join code |
| **Lobby: Join Session** | Enter a join code from the host |
| **Lobby: Leave Session** | Leave the current session |
| **Lobby: Copy Join Code** | Copy the active join code (also on status bar click) |

## Settings

| Setting | Default |
| --- | --- |
| `lobby.serverUrl` | `ws://127.0.0.1:7420/v0/ws` |
| `lobby.displayName` | OS username |

## Dev

```bash
# terminal 1
cargo run -p lobby-server

# terminal 2
bun install
bun run --filter lobby-vscode build
```

Then **Developer: Install Extension from Location…** → `editors/vscode` (or use an Extension Development Host launch).

File sync / cursors / shared terminal UI come next — this drop is session connect only.
