import type { JoinCode, SessionRole } from "./session.js";
import { capabilitiesFor } from "./session.js";

/**
 * Authentication — who you are when entering a session.
 *
 * v0 is anonymous: possession of a join code (or create privilege on the server).
 * Account-based auth is reserved for later; servers ignore unknown methods.
 */
export type AuthnMethod = "join_code" | "account";

export const DEFAULT_AUTHN_METHOD: AuthnMethod = "join_code";

/** Proof presented on create/join. */
export type AuthnProof =
  | { method: "join_code"; joinCode: JoinCode }
  | {
      method: "account";
      /** Reserved — not accepted by v0 servers. */
      token: string;
    };

/**
 * Authorization — what you may do once inside.
 * Derived from `SessionRole` via `capabilitiesFor` (server enforces).
 */
export type AuthzAction =
  | "document.read"
  | "document.write"
  | "terminal.read"
  | "terminal.write"
  | "session.manage";

export function roleAllows(role: SessionRole, action: AuthzAction): boolean {
  const caps = capabilitiesFor(role);
  switch (action) {
    case "document.read":
    case "terminal.read":
      return true;
    case "document.write":
      return caps.editDocuments;
    case "terminal.write":
      return caps.writeTerminal;
    case "session.manage":
      return caps.manageSession;
  }
}

/**
 * Terminal policy (v0):
 * - host + editor: read + write (`terminal.write`)
 * - viewer: read only (observe PTY output, no stdin)
 *
 * Hosts may tighten this later (e.g. editors observe-only); defaults follow role.
 */
export const TERMINAL_POLICY_V0 = {
  host: { read: true, write: true },
  editor: { read: true, write: true },
  viewer: { read: true, write: false },
} as const satisfies Record<
  SessionRole,
  { read: boolean; write: boolean }
>;
