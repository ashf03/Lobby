/**
 * Stdio JSON-lines bridge: Neovim Lua ↔ @lobby/client (Yjs).
 *
 * Request:  {"id":1,"method":"…","params":{…}}
 * Response: {"id":1,"ok":true,"result":…} | {"id":1,"ok":false,"error":"…"}
 * Event:    {"event":"…", …}
 */
import { LobbyClient, type SessionInfo, type TerminalHandle } from "@lobby/client";
import { capabilitiesFor, DEFAULT_WORKSPACE_IGNORE_GLOBS } from "@lobby/protocol";
import * as readline from "node:readline";
import WebSocket from "ws";

(
  globalThis as unknown as { WebSocket: typeof WebSocket }
).WebSocket = WebSocket as unknown as typeof globalThis.WebSocket;

type RpcReq = {
  id: number | string;
  method: string;
  params?: Record<string, unknown>;
};

const MAX_SYNC_BYTES = 1_048_576;

let client: LobbyClient | null = null;
let session: SessionInfo | null = null;
const bound = new Map<
  string,
  { dispose: () => void; applying: boolean }
>();
const terminals = new Map<string, TerminalHandle>();

function emit(payload: Record<string, unknown>): void {
  process.stdout.write(JSON.stringify(payload) + "\n");
}

function reply(
  id: number | string,
  ok: boolean,
  result?: unknown,
  error?: string,
): void {
  if (ok) emit({ id, ok: true, result });
  else emit({ id, ok: false, error: error ?? "error" });
}

function requireClient(): LobbyClient {
  if (!client) throw new Error("not connected");
  return client;
}

function requireSession(): SessionInfo {
  if (!session) throw new Error("not in a session");
  return session;
}

function skipReason(path: string, text: string): string | null {
  if (Buffer.byteLength(text, "utf8") > MAX_SYNC_BYTES) {
    return "file too large for CRDT sync";
  }
  for (const glob of DEFAULT_WORKSPACE_IGNORE_GLOBS) {
    if (matchesIgnore(path, glob)) return "path matches workspace ignore";
  }
  return null;
}

function matchesIgnore(filePath: string, glob: string): boolean {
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
  return filePath === glob || filePath.startsWith(glob + "/");
}

function wireClient(c: LobbyClient): void {
  c.on("presence", (p) => emit({ event: "presence", presence: p }));
  c.on("presenceState", (peers) =>
    emit({ event: "presenceState", peers }),
  );
  c.on("peerJoined", (p) => emit({ event: "peerJoined", participant: p }));
  c.on("peerLeft", (id, reason) =>
    emit({ event: "peerLeft", participantId: id, reason }),
  );
  c.on("sessionEnd", (reason) => {
    emit({ event: "sessionEnd", reason });
    teardownSession();
  });
  c.on("error", (err) => emit({ event: "error", message: err.message }));
  c.on("close", () => {
    emit({ event: "close" });
    teardownAll();
  });
  c.on("terminalOpened", (terminalId, meta) => {
    if (!terminals.has(terminalId)) {
      terminals.set(terminalId, c.attachTerminal(terminalId));
      bindTerminal(terminalId);
    }
    emit({ event: "terminalOpened", terminalId, ...meta });
  });
  c.on("terminalClosed", (terminalId, reason) => {
    terminals.delete(terminalId);
    emit({ event: "terminalClosed", terminalId, reason });
  });
}

function bindTerminal(terminalId: string): void {
  const handle = terminals.get(terminalId);
  if (!handle) return;
  handle.onData((data) => {
    emit({
      event: "terminalOutput",
      terminalId,
      dataBase64: Buffer.from(data).toString("base64"),
    });
  });
  handle.onClose((reason) => {
    terminals.delete(terminalId);
    emit({ event: "terminalClosed", terminalId, reason });
  });
}

function teardownSession(): void {
  for (const b of bound.values()) b.dispose();
  bound.clear();
  terminals.clear();
  session = null;
}

function teardownAll(): void {
  teardownSession();
  if (client) {
    try {
      client.close();
    } catch {
      /* ignore */
    }
  }
  client = null;
}

async function handle(req: RpcReq): Promise<void> {
  const { id, method, params = {} } = req;
  try {
    switch (method) {
      case "ping":
        reply(id, true, { pong: true });
        break;

      case "connect": {
        teardownAll();
        const url = String(params.url ?? "ws://127.0.0.1:7420/v0/ws");
        const displayName = String(params.displayName ?? "neovim");
        client = await LobbyClient.connect({
          url,
          displayName,
          clientLabel: "neovim",
        });
        wireClient(client);
        reply(id, true, { connected: true });
        break;
      }

      case "createSession": {
        const c = requireClient();
        const hostRootPath = String(params.hostRootPath ?? "");
        if (!hostRootPath) throw new Error("hostRootPath required");
        session = await c.createSession({ hostRootPath });
        emit({ event: "session", info: session });
        reply(id, true, session);
        break;
      }

      case "joinSession": {
        const c = requireClient();
        const joinCode = String(params.joinCode ?? "")
          .trim()
          .toUpperCase();
        if (joinCode.length < 4) throw new Error("invalid join code");
        session = await c.joinSession({ joinCode });
        emit({ event: "session", info: session });
        reply(id, true, session);
        break;
      }

      case "leave": {
        if (client) {
          try {
            client.leave();
          } catch {
            /* ignore */
          }
        }
        teardownSession();
        reply(id, true, { left: true });
        break;
      }

      case "close": {
        teardownAll();
        reply(id, true, { closed: true });
        break;
      }

      case "sessionInfo": {
        reply(id, true, session);
        break;
      }

      case "bindDoc": {
        const c = requireClient();
        const info = requireSession();
        const path = String(params.path ?? "");
        const text = String(params.text ?? "");
        if (!path) throw new Error("path required");
        const skip = skipReason(path, text);
        if (skip) {
          reply(id, true, { skipped: true, reason: skip });
          break;
        }
        if (bound.has(path)) {
          reply(id, true, { already: true });
          break;
        }

        const canEdit = capabilitiesFor(info.self.role).editDocuments;
        const ytext = c.getText(path);
        const ydoc = c.getDoc(path);
        const state = { dispose: () => {}, applying: false };
        bound.set(path, state);

        const push = () => {
          const next = ytext.toString();
          state.applying = true;
          emit({ event: "docChange", path, text: next });
          // Lua clears applying via ack; we clear after emit.
          state.applying = false;
        };

        const observer = () => push();
        ytext.observe(observer);
        const onUpdate = (_u: Uint8Array, origin: unknown) => {
          if (origin === "remote") push();
        };
        ydoc.on("update", onUpdate);
        state.dispose = () => {
          ytext.unobserve(observer);
          ydoc.off("update", onUpdate);
        };

        if (ytext.length === 0 && canEdit && text.length > 0) {
          ydoc.transact(() => {
            ytext.insert(0, text);
          }, "local");
        } else if (ytext.length > 0 && ytext.toString() !== text) {
          push();
        }
        reply(id, true, { bound: true, path });
        break;
      }

      case "unbindDoc": {
        const path = String(params.path ?? "");
        const b = bound.get(path);
        if (b) {
          b.dispose();
          bound.delete(path);
        }
        reply(id, true, { unbound: true });
        break;
      }

      case "setDocText": {
        const c = requireClient();
        const info = requireSession();
        if (!capabilitiesFor(info.self.role).editDocuments) {
          reply(id, true, { ignored: true });
          break;
        }
        const path = String(params.path ?? "");
        const text = String(params.text ?? "");
        const b = bound.get(path);
        if (!b || b.applying) {
          reply(id, true, { skipped: true });
          break;
        }
        const current = c.getText(path).toString();
        if (current === text) {
          reply(id, true, { unchanged: true });
          break;
        }
        c.getDoc(path).transact(() => {
          const ytext = c.getText(path);
          ytext.delete(0, ytext.length);
          if (text.length > 0) ytext.insert(0, text);
        }, "local");
        reply(id, true, { ok: true });
        break;
      }

      case "localEdit": {
        const c = requireClient();
        const info = requireSession();
        if (!capabilitiesFor(info.self.role).editDocuments) {
          reply(id, true, { ignored: true });
          break;
        }
        const path = String(params.path ?? "");
        const b = bound.get(path);
        if (!b || b.applying) {
          reply(id, true, { skipped: true });
          break;
        }
        const changes = (params.changes as Array<{
          offset: number;
          delete?: number;
          insert?: string;
        }>) ?? [];
        const ytext = c.getText(path);
        const ydoc = c.getDoc(path);
        ydoc.transact(() => {
          const ordered = [...changes].sort((a, c2) => c2.offset - a.offset);
          for (const ch of ordered) {
            const del = ch.delete ?? 0;
            if (del > 0) ytext.delete(ch.offset, del);
            if (ch.insert) ytext.insert(ch.offset, ch.insert);
          }
        }, "local");
        reply(id, true, { ok: true });
        break;
      }

      case "updatePresence": {
        requireClient().updatePresence(params as never);
        reply(id, true, { ok: true });
        break;
      }

      case "openTerminal": {
        const c = requireClient();
        const info = requireSession();
        if (!capabilitiesFor(info.self.role).writeTerminal) {
          throw new Error("role cannot open terminals");
        }
        const handle = c.openTerminal({
          cols: Number(params.cols ?? 80),
          rows: Number(params.rows ?? 24),
          cwd: params.cwd ? String(params.cwd) : undefined,
          title: params.title ? String(params.title) : "Lobby",
        });
        terminals.set(handle.id, handle);
        bindTerminal(handle.id);
        reply(id, true, { terminalId: handle.id });
        break;
      }

      case "terminalInput": {
        const info = requireSession();
        if (!capabilitiesFor(info.self.role).writeTerminal) {
          reply(id, true, { ignored: true });
          break;
        }
        const terminalId = String(params.terminalId ?? "");
        const handle = terminals.get(terminalId) ?? requireClient().attachTerminal(terminalId);
        terminals.set(terminalId, handle);
        if (typeof params.dataBase64 === "string") {
          handle.write(Buffer.from(params.dataBase64, "base64"));
        } else {
          handle.write(String(params.data ?? ""));
        }
        reply(id, true, { ok: true });
        break;
      }

      case "terminalResize": {
        const terminalId = String(params.terminalId ?? "");
        const handle =
          terminals.get(terminalId) ??
          requireClient().attachTerminal(terminalId);
        terminals.set(terminalId, handle);
        handle.resize(Number(params.cols ?? 80), Number(params.rows ?? 24));
        reply(id, true, { ok: true });
        break;
      }

      case "terminalClose": {
        const terminalId = String(params.terminalId ?? "");
        const handle = terminals.get(terminalId);
        if (handle) handle.close();
        terminals.delete(terminalId);
        reply(id, true, { ok: true });
        break;
      }

      default:
        reply(id, false, undefined, `unknown method: ${method}`);
    }
  } catch (e) {
    reply(id, false, undefined, e instanceof Error ? e.message : String(e));
  }
}

const rl = readline.createInterface({
  input: process.stdin,
  crlfDelay: Infinity,
});

rl.on("line", (line) => {
  const trimmed = line.trim();
  if (!trimmed) return;
  let req: RpcReq;
  try {
    req = JSON.parse(trimmed) as RpcReq;
  } catch {
    emit({ event: "error", message: "invalid JSON from Neovim" });
    return;
  }
  if (req.id === undefined || !req.method) {
    emit({ event: "error", message: "RPC requires id and method" });
    return;
  }
  void handle(req);
});

rl.on("close", () => {
  teardownAll();
  process.exit(0);
});

emit({ event: "ready", bridge: "lobby-neovim-bridge", version: "0.0.0" });
