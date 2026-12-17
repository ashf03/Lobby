import type {
  Participant,
  Presence,
  PresencePatch,
  Session,
  Workspace,
} from "@lobby/protocol";

export type LobbyClientOptions = {
  /** WebSocket URL, e.g. `ws://127.0.0.1:7420/v0/ws` */
  url: string;
  displayName: string;
  /** Label sent in hello (editor name). */
  clientLabel?: string;
  /** Outbound Yjs flush debounce (ms). Default 32. */
  syncFlushMs?: number;
};

export type CreateSessionOptions = {
  hostRootPath: string;
};

export type JoinSessionOptions = {
  joinCode: string;
};

export type SessionInfo = {
  session: Session;
  workspace: Workspace;
  self: Participant;
  reconnectToken: string;
};

export type LobbyClientEvents = {
  open: [];
  close: [code: number, reason: string];
  error: [error: Error];
  session: [info: SessionInfo];
  peerJoined: [participant: Participant];
  peerLeft: [participantId: string, reason?: string];
  presence: [presence: Presence];
  presenceState: [peers: Presence[]];
  sessionEnd: [reason?: string];
  terminalOutput: [terminalId: string, data: Uint8Array];
  terminalOpened: [terminalId: string, meta: { cols: number; rows: number; title?: string }];
  terminalClosed: [terminalId: string, reason?: string];
  message: [type: string, payload: Record<string, unknown>];
};

export type BufferBinding = {
  /** Called when remote (or full) text changes. */
  onChange: (text: string) => void;
};

export type PresenceUpdate = PresencePatch;

export type OpenTerminalOptions = {
  terminalId?: string;
  cols?: number;
  rows?: number;
  cwd?: string;
  title?: string;
};
