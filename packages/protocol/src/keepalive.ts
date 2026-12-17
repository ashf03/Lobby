/**
 * Heartbeats, reconnect, and session idle expiry.
 * Values are defaults; servers may override via env (see `.env.example`).
 */

/** Client → server ping interval. */
export const HEARTBEAT_INTERVAL_MS = 15_000;

/**
 * If no pong (or any message) within this window after a ping,
 * the client treats the connection as dead and reconnects.
 */
export const HEARTBEAT_TIMEOUT_MS = 10_000;

/**
 * After disconnect, a reconnect token remains valid this long.
 * Within the window the peer resumes the same `ParticipantId`.
 */
export const RECONNECT_GRACE_SECS = 120;

/** Opaque token issued on join; used to resume after drop. */
export type ReconnectToken = string;

/**
 * Default idle TTL for a session with no connected peers (seconds).
 * Aligns with `LOBBY_SESSION_IDLE_SECS` in `.env.example`. `0` = disabled.
 */
export const DEFAULT_SESSION_IDLE_SECS = 3600;

/** Hard ceiling on session age from `createdAt`, if set by server (`0` = none). */
export const DEFAULT_SESSION_MAX_AGE_SECS = 0;
