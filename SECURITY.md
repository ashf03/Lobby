# Security Policy

Lobby is built for shared editing and shared terminals. That means sessions can
expose code, commands, and environment context to every participant. We take
security seriously from day one.

## Supported versions

Lobby is pre-1.0. Security fixes will target the latest `main` / default branch
unless noted otherwise in a release.

## What to report

Please report anything that could let an attacker:

- Join or observe a session without authorization
- Escalate privileges inside a session (e.g. host-only actions)
- Escape a shared terminal or host sandbox
- Tamper with sync / CRDT state to corrupt or inject into others' buffers
- Steal tokens, credentials, or session secrets
- Abuse the relay / signaling layer for DoS or MITM

## How to report

**Do not open a public GitHub issue for security bugs.**

Email: **TODO: add your security contact email**  
(Or use private security advisories on the host once the repo is published.)

Include:

1. A short description of the issue
2. Steps to reproduce (or a PoC if safe)
3. Impact assessment (who can exploit it, what's at risk)
4. Affected components (server, protocol, specific editor adapter)

We aim to acknowledge reports within a few days and keep you updated as we
investigate and fix.

## Safe harbor

We welcome good-faith research. Please:

- Avoid privacy violations, data destruction, and service disruption beyond
  what's needed to demonstrate the issue
- Give us reasonable time to fix before public disclosure
- Do not access data that isn't yours beyond what's required for the report

## Session hygiene (users)

Until sandboxing and permissions mature:

- Only invite people you trust into a session
- Treat shared terminals like sharing your shell
- Prefer disposable or limited environments for untrusted collaborators
- Rotate or revoke session codes after sensitive work
