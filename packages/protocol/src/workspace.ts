/**
 * Lobby workspace model (reference types).
 *
 * A session always has exactly one workspace: the file tree peers edit.
 * Default mode is live mount of the host's project directory.
 */

/** How the session's file tree relates to the host machine. */
export type WorkspaceMode = "live_mount" | "snapshot";

/**
 * `live_mount` — workspace root is a real directory on the host.
 * Edits sync to that tree; shared terminals run against it.
 *
 * `snapshot` — workspace is a copy/capture detached from live host disk
 * (ephemeral or sandboxed). Optional later; not the MVP default.
 */
export const DEFAULT_WORKSPACE_MODE: WorkspaceMode = "live_mount";

/** Opaque id for the workspace within a session (usually 1:1 with the session). */
export type WorkspaceId = string;

/**
 * Host-local absolute path. Never required for non-host peers on the wire;
 * they see logical paths under the workspace root (`/`, `src/main.ts`, …).
 */
export type HostPath = string;

/** POSIX-style path relative to the workspace root, using `/` separators. */
export type WorkspacePath = string;

export type Workspace = {
  id: WorkspaceId;
  mode: WorkspaceMode;
  /**
   * Host-only absolute path when `mode` is `live_mount`.
   * Omitted or null for peers; never trusted from non-host clients.
   */
  hostRootPath?: HostPath;
  /**
   * Glob patterns excluded from sync (node_modules, target, .git, …).
   * Applied relative to the workspace root.
   */
  ignoreGlobs: string[];
  /** ISO-8601 — when the workspace was bound to the session. */
  attachedAt: string;
};

/** Sensible default ignores for a coding workspace (hosts may extend). */
export const DEFAULT_WORKSPACE_IGNORE_GLOBS: readonly string[] = [
  "**/.git/**",
  "**/node_modules/**",
  "**/target/**",
  "**/dist/**",
  "**/.DS_Store",
];
