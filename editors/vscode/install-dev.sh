#!/usr/bin/env bash
# Install Lobby into Cursor/VS Code extensions folder (no F5 / EDH needed).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
EXT="$ROOT/editors/vscode"

echo "Building extension…"
(cd "$ROOT" && bun run --filter lobby-vscode build)

# Prefer VS Code; allow CURSOR=1 or --cursor for Cursor installs.
EXT_DIR=""
if [[ "${1:-}" == "--cursor" || "${CURSOR:-}" == "1" ]]; then
  mkdir -p "$HOME/.cursor/extensions"
  EXT_DIR="$HOME/.cursor/extensions"
elif [[ -d "$HOME/.vscode/extensions" ]]; then
  EXT_DIR="$HOME/.vscode/extensions"
elif [[ -d "$HOME/.cursor/extensions" ]]; then
  EXT_DIR="$HOME/.cursor/extensions"
else
  mkdir -p "$HOME/.vscode/extensions"
  EXT_DIR="$HOME/.vscode/extensions"
fi

TARGET="$EXT_DIR/lobby.lobby-vscode-0.0.0"
rm -rf "$TARGET"
mkdir -p "$TARGET"
rsync -a --delete \
  --exclude node_modules \
  --exclude .git \
  "$EXT/" "$TARGET/"

# Cursor/VS Code only load folders listed in extensions.json
python3 - "$EXT_DIR" <<'PY'
import json, sys, time
from pathlib import Path

ext_dir = Path(sys.argv[1])
path = ext_dir / "extensions.json"
data = json.loads(path.read_text()) if path.exists() else []
ext_id = "lobby.lobby-vscode"
loc = str(ext_dir / "lobby.lobby-vscode-0.0.0")
data = [e for e in data if e.get("identifier", {}).get("id") != ext_id]
data.append({
    "identifier": {"id": ext_id},
    "version": "0.0.0",
    "location": {
        "$mid": 1,
        "fsPath": loc,
        "external": "file://" + loc,
        "path": loc,
        "scheme": "file",
    },
    "relativeLocation": "lobby.lobby-vscode-0.0.0",
    "metadata": {
        "isApplicationScoped": False,
        "isMachineScoped": False,
        "isBuiltin": False,
        "installedTimestamp": int(time.time() * 1000),
        "pinned": False,
        "source": "vsix",
        "private": True,
        "isPreReleaseVersion": False,
        "hasPreReleaseVersion": False,
        "preRelease": False,
    },
})
path.write_text(json.dumps(data))
print(f"Registered {ext_id} in {path}")
PY

echo "Installed → $TARGET"
echo
echo "Next:"
echo "  1. Cmd+Shift+P → Developer: Reload Window"
echo "  2. Cmd+Shift+P → Lobby: Start Session"
echo "  (lobby-server must be on ws://127.0.0.1:7420/v0/ws)"
