/**
 * Shared terminal policy. See docs/terminals.md.
 */

import type { SessionRole } from "./session.js";

/** Who may type into a shared PTY. */
export type TerminalInputArbitration = "multi_writer" | "host_only";

/** v0: any role with writeTerminal may send stdin. */
export const TERMINAL_INPUT_ARBITRATION: TerminalInputArbitration = "multi_writer";

export type TerminalCloseReason =
  | "client"
  | "host_disconnect"
  | "session_end"
  | "error"
  | "server";

export type PtyMode = "local" | "relay";

export const DEFAULT_PTY_MODE: PtyMode = "local";

export function canOpenTerminal(role: SessionRole): boolean {
  return role === "host" || role === "editor";
}

export function canWriteTerminal(role: SessionRole): boolean {
  return role === "host" || role === "editor";
}
