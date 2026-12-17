import type { ParticipantId } from "./session.js";
import type { WorkspacePath } from "./workspace.js";

/**
 * CRDT strategy: Yjs on clients, yrs on the Rust server.
 * Full policy: docs/sync.md.
 */

export type CrdtStack = "yjs-yrs";

export const CRDT_STACK: CrdtStack = "yjs-yrs";

/** Well-known doc id for the workspace directory tree CRDT. */
export const TREE_DOC_ID = "." as const;

/**
 * v0: one collaborative text doc per workspace file.
 * `docId` equals the workspace-relative path.
 */
export function docIdForPath(path: WorkspacePath): string {
  return path;
}

/** Inverse of `docIdForPath` while v0 keeps 1:1 path mapping. */
export function pathForDocId(docId: string): WorkspacePath {
  return docId;
}

/** Default max UTF-8 bytes for a file to enter CRDT sync (above → lock). */
export const DEFAULT_SYNC_MAX_FILE_BYTES = 1_048_576;

/** Default max bytes for a single `sync.update` envelope payload. */
export const DEFAULT_SYNC_MAX_UPDATE_BYTES = 512_000;

/** Outbound CRDT flush coalesce window (ms). */
export const DEFAULT_SYNC_FLUSH_DEBOUNCE_MS = 32;

export type FileSyncMode = "crdt" | "lock" | "skip";

export type TreeEntryKind = "file" | "dir";

export type TreeOpKind = "create" | "delete" | "rename" | "move";

export type TreeOp = {
  kind: TreeOpKind;
  /** Path being created/deleted, or source path for rename/move. */
  path: WorkspacePath;
  /** Destination path for rename/move. */
  toPath?: WorkspacePath;
  entryKind?: TreeEntryKind;
  /** How this file syncs; dirs omit or ignore. */
  syncMode?: FileSyncMode;
};

export type TreeConflictReason =
  | "same_path"
  | "type_mismatch"
  | "rename_delete"
  | "other";

export type TreeConflict = {
  path: WorkspacePath;
  reason: TreeConflictReason;
  participantIds?: ParticipantId[];
  message?: string;
};

export type UndoPolicy = "local_only";

export const UNDO_POLICY: UndoPolicy = "local_only";
