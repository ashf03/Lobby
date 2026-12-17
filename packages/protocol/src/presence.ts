import type { ParticipantId } from "./session.js";
import type { WorkspacePath } from "./workspace.js";

/**
 * Ephemeral collaboration signals: who is here, what file they are in,
 * and where their cursor/selection is.
 *
 * Roster join/leave stays on session messages (`session.peer_joined` /
 * `session.peer_left`). Presence is the per-peer editing spotlight.
 */

/** UTF-16 code-unit offset from the start of the document (VS Code / JS string index). */
export type DocOffset = number;

/** 0-based line and column; optional convenience for editor UI. */
export type DocLineCol = {
  line: number;
  column: number;
};

export type PresenceCursor = {
  path: WorkspacePath;
  offset: DocOffset;
} & Partial<DocLineCol>;

/**
 * Selection within a single file. `anchor` is where the selection started;
 * `head` is the moving end (caret). Collapsed when equal → caret only.
 */
export type PresenceSelection = {
  path: WorkspacePath;
  anchorOffset: DocOffset;
  headOffset: DocOffset;
  anchorLine?: number;
  anchorColumn?: number;
  headLine?: number;
  headColumn?: number;
};

export type Presence = {
  participantId: ParticipantId;
  /** Echo of roster display name; may change via `presence.update`. */
  displayName: string;
  /** File currently focused; `null` if none / unknown. */
  activePath: WorkspacePath | null;
  cursor: PresenceCursor | null;
  selection: PresenceSelection | null;
  /** ISO-8601 last presence mutation from this peer. */
  updatedAt: string;
  /**
   * Server-assigned highlight color (e.g. `#RRGGBB`) so all clients agree.
   * Stable for the participant's lifetime in the session.
   */
  color: string;
};

/** Client may send a partial patch; omitted fields stay unchanged server-side. */
export type PresencePatch = {
  displayName?: string;
  activePath?: WorkspacePath | null;
  cursor?: PresenceCursor | null;
  selection?: PresenceSelection | null;
};

/** Clear cursor + selection when leaving a document or blurring. */
export function clearCaretFields(
  patch: PresencePatch = {},
): PresencePatch {
  return {
    ...patch,
    cursor: null,
    selection: null,
  };
}
