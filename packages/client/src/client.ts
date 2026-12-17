import { PROTOCOL_VERSION } from "@lobby/protocol";
import type { Participant, Presence, Session, Workspace } from "@lobby/protocol";

import { bindBuffer, type BufferHandle } from "./buffer.js";
import { PresenceMap, normalizePatch } from "./presence.js";
import { DocManager } from "./sync.js";
import { TerminalManager, type TerminalHandle } from "./terminal.js";
import {
  decodeEnvelope,
  encodeEnvelope,
  newId,
} from "./transport.js";
import type {
  BufferBinding,
  CreateSessionOptions,
  JoinSessionOptions,
  LobbyClientEvents,
  LobbyClientOptions,
  OpenTerminalOptions,
  PresenceUpdate,
  SessionInfo,
} from "./types.js";

type EventKey = keyof LobbyClientEvents;
type Handler = (...args: never[]) => void;

export class LobbyClient {
  readonly url: string;
  readonly displayName: string;

  private ws: WebSocket | null = null;
  private pending = new Map<
    string,
    { resolve: (v: unknown) => void; reject: (e: Error) => void }
  >();
  private helloDone = false;
  private listeners = new Map<EventKey, Set<Handler>>();
  private docs: DocManager;
  private presence = new PresenceMap();
  private terminals: TerminalManager;
  private sessionInfo: SessionInfo | null = null;
  private closed = false;

  private constructor(private opts: LobbyClientOptions) {
    this.url = opts.url;
    this.displayName = opts.displayName;
    this.docs = new DocManager(
      (message) => this.send(message),
      opts.syncFlushMs,
    );
    this.terminals = new TerminalManager((message) => this.send(message));
  }

  static async connect(opts: LobbyClientOptions): Promise<LobbyClient> {
    const client = new LobbyClient(opts);
    await client.openSocket();
    await client.hello();
    return client;
  }

  get session(): SessionInfo | null {
    return this.sessionInfo;
  }

  on<K extends EventKey>(
    event: K,
    handler: (...args: LobbyClientEvents[K]) => void,
  ): () => void {
    let set = this.listeners.get(event);
    if (!set) {
      set = new Set();
      this.listeners.set(event, set);
    }
    set.add(handler as Handler);
    return () => set!.delete(handler as Handler);
  }

  async createSession(options: CreateSessionOptions): Promise<SessionInfo> {
    const raw = await this.request("session.create", {
      type: "session.create",
      displayName: this.displayName,
      hostRootPath: options.hostRootPath,
    });
    return this.acceptSession(raw, "session.created");
  }

  async joinSession(options: JoinSessionOptions): Promise<SessionInfo> {
    const raw = await this.request("session.join", {
      type: "session.join",
      displayName: this.displayName,
      auth: { method: "join_code", joinCode: options.joinCode },
    });
    return this.acceptSession(raw, "session.joined");
  }

  async reconnect(): Promise<SessionInfo> {
    if (!this.sessionInfo) throw new Error("no session to reconnect");
    const { session, self, reconnectToken } = this.sessionInfo;
    const raw = await this.request("session.reconnect", {
      type: "session.reconnect",
      sessionId: session.id,
      participantId: self.id,
      reconnectToken,
    });
    return this.acceptSession(raw, "session.resumed");
  }

  leave(): void {
    this.send({ type: "session.leave" });
    this.sessionInfo = null;
  }

  endSession(): void {
    this.send({ type: "session.end", reason: "host_ended" });
  }

  /** Yjs document for a workspace path. */
  getDoc(path: string) {
    return this.docs.getDoc(path);
  }

  getText(path: string) {
    return this.docs.getText(path);
  }

  bindBuffer(path: string, binding: BufferBinding): BufferHandle {
    return bindBuffer(this.docs, path, binding);
  }

  updatePresence(patch: PresenceUpdate): void {
    this.send({ type: "presence.update", patch: normalizePatch(patch) });
  }

  listPresence(): Presence[] {
    return this.presence.list();
  }

  openTerminal(opts?: OpenTerminalOptions): TerminalHandle {
    return this.terminals.open(opts);
  }

  attachTerminal(terminalId: string): TerminalHandle {
    return this.terminals.attach(terminalId);
  }

  close(): void {
    this.closed = true;
    this.docs.destroy();
    this.terminals.destroy();
    for (const [, p] of this.pending) p.reject(new Error("client closed"));
    this.pending.clear();
    this.ws?.close();
    this.ws = null;
  }

  private acceptSession(
    raw: unknown,
    expectedType: string,
  ): SessionInfo {
    const msg = raw as Record<string, unknown>;
    if (msg.type !== expectedType) {
      throw new Error(`expected ${expectedType}, got ${String(msg.type)}`);
    }
    const info: SessionInfo = {
      session: msg.session as Session,
      workspace: msg.workspace as Workspace,
      self: msg.self as Participant,
      reconnectToken: msg.reconnectToken as string,
    };
    this.sessionInfo = info;
    this.emit("session", info);
    return info;
  }

  private async openSocket(): Promise<void> {
    await new Promise<void>((resolve, reject) => {
      const ws = new WebSocket(this.url);
      this.ws = ws;
      ws.addEventListener("open", () => {
        this.emit("open");
        resolve();
      });
      ws.addEventListener("error", () => {
        reject(new Error("WebSocket error"));
      });
      ws.addEventListener("close", (ev) => {
        this.emit("close", ev.code, ev.reason);
        if (!this.closed) {
          for (const [, p] of this.pending) {
            p.reject(new Error("socket closed"));
          }
          this.pending.clear();
        }
      });
      ws.addEventListener("message", (ev) => {
        void this.onMessage(String(ev.data));
      });
    });
  }

  private async hello(): Promise<void> {
    const raw = await this.request("hello", {
      type: "hello",
      maxVersion: PROTOCOL_VERSION,
      client: this.opts.clientLabel ?? "lobby-client",
    });
    const msg = raw as Record<string, unknown>;
    if (msg.type === "hello_err") {
      throw new Error(`hello_err: ${String(msg.message ?? msg.reason)}`);
    }
    if (msg.type !== "hello_ok") {
      throw new Error(`unexpected hello response: ${String(msg.type)}`);
    }
    this.helloDone = true;
  }

  private async onMessage(raw: string): Promise<void> {
    let env;
    try {
      env = decodeEnvelope(raw);
    } catch (e) {
      this.emit("error", e instanceof Error ? e : new Error(String(e)));
      return;
    }
    const msg = env.message;
    const type = String(msg.type ?? "");

    if (env.id && this.pending.has(env.id)) {
      const p = this.pending.get(env.id)!;
      this.pending.delete(env.id);
      if (type === "error") {
        p.reject(
          new Error(`${String(msg.code)}: ${String(msg.message)}`),
        );
      } else {
        p.resolve(msg);
      }
    }

    switch (type) {
      case "presence.state":
        this.presence.setState((msg.peers as Presence[]) ?? []);
        this.emit("presenceState", this.presence.list());
        break;
      case "presence.peer":
        this.presence.upsert(msg.presence as Presence);
        this.emit("presence", msg.presence as Presence);
        break;
      case "session.peer_joined":
        this.emit("peerJoined", msg.participant as Participant);
        break;
      case "session.peer_left":
        this.presence.remove(String(msg.participantId));
        this.emit(
          "peerLeft",
          String(msg.participantId),
          msg.reason as string | undefined,
        );
        break;
      case "session.end":
        this.emit("sessionEnd", msg.reason as string | undefined);
        this.sessionInfo = null;
        break;
      case "sync.update":
        this.docs.applyRemoteUpdate(
          String(msg.docId),
          String(msg.updateBase64 ?? ""),
        );
        break;
      case "sync.step2":
        this.docs.handleStep2(
          String(msg.docId),
          String(msg.updateBase64 ?? ""),
        );
        break;
      case "terminal.output":
        this.terminals.handleOutput(
          String(msg.terminalId),
          String(msg.dataBase64 ?? ""),
        );
        this.emit(
          "terminalOutput",
          String(msg.terminalId),
          // decode for event consumers
          Uint8Array.from(
            atob(String(msg.dataBase64 ?? "")),
            (c) => c.charCodeAt(0),
          ),
        );
        break;
      case "terminal.opened":
        this.terminals.attach(String(msg.terminalId));
        this.emit("terminalOpened", String(msg.terminalId), {
          cols: Number(msg.cols),
          rows: Number(msg.rows),
          title: msg.title as string | undefined,
        });
        break;
      case "terminal.close":
        this.terminals.handleClosed(
          String(msg.terminalId),
          msg.reason as string | undefined,
        );
        this.emit(
          "terminalClosed",
          String(msg.terminalId),
          msg.reason as string | undefined,
        );
        break;
      case "pong":
        break;
      default:
        this.emit("message", type, msg);
    }
  }

  private send(message: Record<string, unknown>, id?: string): void {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
      throw new Error("WebSocket not open");
    }
    if (!this.helloDone && message.type !== "hello") {
      throw new Error("send hello first");
    }
    this.ws.send(encodeEnvelope(message, id));
  }

  private request(
    _label: string,
    message: Record<string, unknown>,
  ): Promise<unknown> {
    const id = newId();
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      try {
        this.send(message, id);
      } catch (e) {
        this.pending.delete(id);
        reject(e instanceof Error ? e : new Error(String(e)));
      }
      setTimeout(() => {
        if (this.pending.has(id)) {
          this.pending.delete(id);
          reject(new Error(`timeout waiting for response to ${String(message.type)}`));
        }
      }, 10_000);
    });
  }

  private emit<K extends EventKey>(
    event: K,
    ...args: LobbyClientEvents[K]
  ): void {
    const set = this.listeners.get(event);
    if (!set) return;
    for (const h of set) {
      (h as (...a: LobbyClientEvents[K]) => void)(...args);
    }
  }
}
