import * as path from "node:path";
import * as vscode from "vscode";
import { DEFAULT_WORKSPACE_IGNORE_GLOBS } from "@lobby/protocol";

const MAX_SYNC_BYTES = 1_048_576;

/** Workspace-relative path with `/` separators, or null if outside the folder. */
export function workspacePathForUri(uri: vscode.Uri): string | null {
  if (uri.scheme !== "file") return null;
  const folder = vscode.workspace.getWorkspaceFolder(uri);
  if (!folder) return null;
  const rel = path.relative(folder.uri.fsPath, uri.fsPath);
  if (!rel || rel.startsWith("..") || path.isAbsolute(rel)) return null;
  return rel.split(path.sep).join("/");
}

export function shouldSkipSync(
  workspacePath: string,
  byteLength: number,
): string | null {
  if (byteLength > MAX_SYNC_BYTES) return "file too large for CRDT sync";
  for (const glob of DEFAULT_WORKSPACE_IGNORE_GLOBS) {
    if (matchesSimpleGlob(workspacePath, glob)) {
      return "path matches workspace ignore";
    }
  }
  return null;
}

/** Minimal glob matcher for our default ignore list (**, *, exact segments). */
function matchesSimpleGlob(filePath: string, glob: string): boolean {
  const normalized = glob.replace(/^\*\*\//, "").replace(/\/\*\*$/, "");
  if (glob.startsWith("**/") && glob.endsWith("/**")) {
    const mid = glob.slice(3, -3);
    return (
      filePath === mid ||
      filePath.startsWith(mid + "/") ||
      filePath.includes("/" + mid + "/") ||
      filePath.endsWith("/" + mid)
    );
  }
  if (glob.startsWith("**/")) {
    const rest = glob.slice(3);
    return filePath === rest || filePath.endsWith("/" + rest);
  }
  if (glob.includes("*")) {
    const re = new RegExp(
      "^" +
        glob
          .split("*")
          .map((p) => p.replace(/[.+?^${}()|[\]\\]/g, "\\$&"))
          .join(".*") +
        "$",
    );
    return re.test(filePath);
  }
  return filePath === normalized || filePath.startsWith(normalized + "/");
}
