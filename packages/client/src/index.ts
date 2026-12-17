export { LobbyClient } from "./client.js";
export { bindBuffer, type BufferHandle } from "./buffer.js";
export { DocManager } from "./sync.js";
export { PresenceMap } from "./presence.js";
export { TerminalManager, type TerminalHandle } from "./terminal.js";
export type {
  BufferBinding,
  CreateSessionOptions,
  JoinSessionOptions,
  LobbyClientEvents,
  LobbyClientOptions,
  OpenTerminalOptions,
  PresenceUpdate,
  SessionInfo,
} from "./types.js";

export { PROTOCOL_VERSION } from "@lobby/protocol";
