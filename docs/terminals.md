# Shared terminals

Shared PTYs in a Lobby session: multiple tabs, role-gated input, output fan-out
to every peer.

## Where the shell runs

| Mode | Env | Behavior |
| --- | --- | --- |
| **`local`** (self-host default) | `LOBBY_PTY_MODE=local` | `lobby-server` spawns the PTY (cwd = host workspace / `LOBBY_PTY_CWD`) |
| **`relay`** | `LOBBY_PTY_MODE=relay` | Server only forwards `terminal.*`; the **host client** owns the real PTY (future editor bridge) |

v0 self-host uses **`local`** so you can test without an editor adapter. A public relay should use **`relay`** (or disable PTYs) — never spawn shells for strangers on your box. See [sandbox.md](./sandbox.md).

## Roles (attach / write)

Everyone in the session **attaches** automatically (receives `terminal.output`).

| Role | Open / resize / close | stdin (`terminal.input`) | stdout |
| --- | --- | --- | --- |
| `host` | yes | yes | yes |
| `editor` | yes | yes | yes |
| `viewer` | no | **no** | yes (observe) |

Matches `TERMINAL_POLICY_V0` / `writeTerminal` in the session model.

## Multiplexing & tabs

- Many terminals per session, keyed by client-chosen `terminalId` (UUID recommended).
- Each tab has cols/rows; `terminal.resize` syncs size to the PTY and peers.
- Optional `title` / `cwd` on open for UI.

## Input arbitration (decision)

**Multi-writer:** any peer with `terminal.write` may send `terminal.input` to the same tab.

| Option | Verdict |
| --- | --- |
| **Multi-writer (chosen)** | Matches pair-programming; same as file edit concurrency |
| Single writer (host-only or lock) | Safer; can add as session flag later |

No input locking in v0. Peers should expect interleaved keystrokes.

## Output fan-out

Server (local mode) or host bridge (relay mode) emits `terminal.output` (`dataBase64`).
Server broadcasts to all connected peers in the session (including the origin, so UIs stay consistent — clients may ignore echo if they already painted local echo; v0 server **includes** origin).

## Host crash / disconnect recovery

| Event | Behavior |
| --- | --- |
| Host disconnect (reconnect grace) | **All PTYs closed**; `terminal.close` with `reason: "host_disconnect"` to everyone |
| Host reconnect | Terminals are **not** restored; host/editors open new tabs |
| Non-host disconnect | PTYs keep running; peer misses output until reconnect (no scrollback buffer in v0) |
| `session.end` / idle reap | All PTYs killed |

v0 does not persist scrollback. Clients clear terminal UI on `terminal.close`.

## Wire messages

| Type | Direction | Purpose |
| --- | --- | --- |
| `terminal.open` | C→S | Create tab (`terminalId`, cols, rows, optional cwd/title) |
| `terminal.opened` | S→C | Ack + roster notification |
| `terminal.input` | C→S | stdin (writers only) |
| `terminal.output` | S→C | stdout/stderr bytes |
| `terminal.resize` | C→S | cols/rows |
| `terminal.close` | C→S or S→C | Tear down (`reason` optional) |

## Dangerous commands

Server does **not** try to parse shell for malware. Hosts should sandbox — [sandbox.md](./sandbox.md). Optional client-side warnings can pattern-match later; not enforced in v0 server.
