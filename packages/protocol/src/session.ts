/**
 * Lobby session model (reference types).
 *
 * The Rust server is the source of truth at runtime; these types are the
 * shared contract for clients and docs. Wire messages come in a later step.
 */

import type { WorkspaceId } from "./workspace.js";

/** Opaque session id (server-issued, not the human join code). */
export type SessionId = string;

/** Short shareable code peers type to join (server-issued). */
export type JoinCode = string;

/** Opaque participant id within a session (server-issued per connection/identity). */
export type ParticipantId = string;

/**
 * Capability role inside a session.
 *
 * - `host` — created the session (or received transfer); full control
 * - `editor` — can edit buffers and (by default) use shared terminals
 * - `viewer` — read-only buffers + observe terminals; no write input
 */
export type SessionRole = "host" | "editor" | "viewer";

/** Lifecycle of a session room. */
export type SessionState = "active" | "ending" | "closed";

export type Participant = {
  id: ParticipantId;
  /** Display name shown in presence UI; not unique. */
  displayName: string;
  role: SessionRole;
  /** ISO-8601 timestamp when this participant joined. */
  joinedAt: string;
};

export type Session = {
  id: SessionId;
  /** Current join code; may be rotated by the host without changing `id`. */
  joinCode: JoinCode;
  /** Participant id of the current host. Always a member of `participants`. */
  hostId: ParticipantId;
  participants: Participant[];
  state: SessionState;
  /** ISO-8601 creation time. */
  createdAt: string;
  /** Workspace bound to this session (exactly one). See `workspace.ts`. */
  workspaceId: WorkspaceId;
};

/** Permissions implied by role (enforcement is server-side). */
export type SessionCapabilities = {
  editDocuments: boolean;
  /** Observe PTY output. Always true in v0 for connected peers. */
  readTerminal: boolean;
  /** Send PTY input / open terminals. */
  writeTerminal: boolean;
  /** Kick, rotate join code, transfer host, end session, change roles. */
  manageSession: boolean;
};

export function capabilitiesFor(role: SessionRole): SessionCapabilities {
  switch (role) {
    case "host":
      return {
        editDocuments: true,
        readTerminal: true,
        writeTerminal: true,
        manageSession: true,
      };
    case "editor":
      return {
        editDocuments: true,
        readTerminal: true,
        writeTerminal: true,
        manageSession: false,
      };
    case "viewer":
      return {
        editDocuments: false,
        readTerminal: true,
        writeTerminal: false,
        manageSession: false,
      };
  }
}

/** Default role when joining via join code (host is assigned on create). */
export const DEFAULT_JOIN_ROLE: SessionRole = "editor";
