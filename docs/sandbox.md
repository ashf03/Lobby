# Sandbox guidance (shared terminals)

Shared terminals are a full shell on whoever runs the PTY. Treat a Lobby session
like handing someone SSH to that machine.

## Do

- Run `lobby-server` with `LOBBY_PTY_MODE=local` only on a machine/workspace you trust
- Prefer a dedicated user or container for collab sessions
- Use disposable VMs / Codespaces / Docker for untrusted guests
- Keep `LOBBY_MAX_PEERS_PER_SESSION` small
- Rotate join codes after sensitive work
- For a public relay: set `LOBBY_PTY_MODE=relay` or disable PTYs entirely

## Don’t

- Expose an open relay with `LOBBY_PTY_MODE=local` on the public internet
- Collab as root
- Mount secrets (cloud keys, `.ssh`, password managers) into the session cwd
- Assume viewers are harmless — they still see terminal output (secrets in cleartext)

## Suggested Docker sketch

```bash
docker run --rm -it \
  -p 7420:7420 \
  -v "$PWD:/workspace:rw" \
  -e LOBBY_PTY_MODE=local \
  -e LOBBY_PTY_CWD=/workspace \
  -e LOBBY_HOST=0.0.0.0 \
  your-lobby-image
```

Drop capabilities, read-only rootfs, and network egress policies as needed.

## Dangerous-command warnings

v0 does **not** block `rm -rf`, `curl | sh`, etc. Optional editor UX may warn on
patterns later; never rely on that as a security boundary.
