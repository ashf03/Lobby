import type { AuthnProof } from "./auth.js";
import type { ReconnectToken } from "./keepalive.js";
import type { Presence, PresencePatch } from "./presence.js";
import type {
  Participant,
  ParticipantId,
  Session,
  SessionId,
  SessionRole,
} from "./session.js";
import type { TreeConflict, TreeOp } from "./sync.js";
import type { TerminalCloseReason } from "./terminal.js";
import type { ProtocolVersion } from "./version.js";
import type { HostPath, Workspace } from "./workspace.js";

/**
 * Every frame on the wire is an Envelope.
 * `v` is negotiated in `hello`; afterward both sides send the agreed version.
 */
export type Envelope<T extends WireMessage = WireMessage> = {
  v: ProtocolVersion;
  /** Correlates request/response; optional for one-way events. */
  id?: string;
  message: T;
};

export type WireMessage =
  | Hello
  | HelloOk
  | HelloErr
  | SessionCreate
  | SessionCreated
  | SessionJoin
  | SessionJoined
  | SessionReconnect
  | SessionResumed
  | SessionLeave
  | SessionEnd
  | SessionState
  | PeerJoined
  | PeerLeft
  | PeerRoleChanged
  | PresenceUpdate
  | PresenceState
  | PresencePeer
  | Ping
  | Pong
  | ErrorMessage
  | SyncUpdate
  | SyncStep1
  | SyncStep2
  | TreeOpMessage
  | TreeConflictMessage
  | TerminalOpen
  | TerminalOpened
  | TerminalInput
  | TerminalOutput
  | TerminalResize
  | TerminalClose;

// --- handshake / versioning ---

export type Hello = {
  type: "hello";
  /** Highest protocol version this client supports. */
  maxVersion: ProtocolVersion;
  /** Client label for logs (editor name/version), not auth. */
  client?: string;
};

export type HelloOk = {
  type: "hello_ok";
  /** Version both sides will use for this connection. */
  version: ProtocolVersion;
  heartbeatIntervalMs: number;
  heartbeatTimeoutMs: number;
  reconnectGraceSecs: number;
};

export type HelloErr = {
  type: "hello_err";
  reason: "version_unsupported" | "server_error";
  /** Server's accepted versions, if version mismatch. */
  acceptedVersions?: ProtocolVersion[];
  message?: string;
};

// --- session lifecycle ---

export type SessionCreate = {
  type: "session.create";
  displayName: string;
  /** Host workspace root for live_mount (host-local; not echoed to peers). */
  hostRootPath: HostPath;
};

export type SessionCreated = {
  type: "session.created";
  session: Session;
  workspace: Workspace;
  self: Participant;
  reconnectToken: ReconnectToken;
};

export type SessionJoin = {
  type: "session.join";
  displayName: string;
  auth: AuthnProof;
  /** Optional requested role; server may ignore (v0: always default join role). */
  requestedRole?: SessionRole;
};

export type SessionJoined = {
  type: "session.joined";
  session: Session;
  workspace: Workspace;
  self: Participant;
  reconnectToken: ReconnectToken;
};

export type SessionReconnect = {
  type: "session.reconnect";
  sessionId: SessionId;
  participantId: ParticipantId;
  reconnectToken: ReconnectToken;
};

export type SessionResumed = {
  type: "session.resumed";
  session: Session;
  workspace: Workspace;
  self: Participant;
  /** Fresh token; previous one is invalidated. */
  reconnectToken: ReconnectToken;
};

export type SessionLeave = {
  type: "session.leave";
};

export type SessionEnd = {
  type: "session.end";
  /** Host-only (or server idle expiry). */
  reason?: "host_ended" | "idle_expired" | "max_age" | "server";
};

export type SessionState = {
  type: "session.state";
  session: Session;
  workspace: Workspace;
};

export type PeerJoined = {
  type: "session.peer_joined";
  participant: Participant;
};

export type PeerLeft = {
  type: "session.peer_left";
  participantId: ParticipantId;
  reason?: "leave" | "disconnect" | "kicked" | "timeout";
};

export type PeerRoleChanged = {
  type: "session.peer_role_changed";
  participantId: ParticipantId;
  role: SessionRole;
  /** Present when host transferred. */
  hostId?: ParticipantId;
};

// --- presence ---

/** Client → server: patch own presence (server fans out `presence.peer`). */
export type PresenceUpdate = {
  type: "presence.update";
  patch: PresencePatch;
};

/** Server → client: full presence map (after join/resume and on request). */
export type PresenceState = {
  type: "presence.state";
  peers: Presence[];
};

/** Server → client: one peer's presence replaced after a patch or join. */
export type PresencePeer = {
  type: "presence.peer";
  presence: Presence;
};

// --- keepalive ---

export type Ping = {
  type: "ping";
  /** Client/server monotonic ms for RTT; opaque to peer. */
  t?: number;
};

export type Pong = {
  type: "pong";
  t?: number;
};

// --- errors ---

export type ErrorCode =
  | "unauthorized"
  | "forbidden"
  | "not_found"
  | "conflict"
  | "bad_request"
  | "rate_limited"
  | "internal";

export type ErrorMessage = {
  type: "error";
  code: ErrorCode;
  message: string;
  /** Echo of the request `id` when this answers a correlated call. */
  ref?: string;
};

// --- sync / terminal (payloads filled in later phases; types reserve the wire) ---

/** Opaque Yjs/`yrs` update bytes as base64 for JSON transport. */
export type SyncUpdate = {
  type: "sync.update";
  docId: string;
  updateBase64: string;
};

/** Client → server (or peer via server): Yjs state vector for catch-up. */
export type SyncStep1 = {
  type: "sync.step1";
  docId: string;
  /** Base64-encoded state vector. */
  stateVectorBase64: string;
};

/** Reply with updates the sender lacks (Yjs step2 / encoded state). */
export type SyncStep2 = {
  type: "sync.step2";
  docId: string;
  updateBase64: string;
};

export type TreeOpMessage = {
  type: "tree.op";
  op: TreeOp;
  /** Client op id for ack/conflict correlation; optional. */
  opId?: string;
};

export type TreeConflictMessage = {
  type: "tree.conflict";
  conflict: TreeConflict;
  /** Echo of `tree.op` `opId` when this answers a specific op. */
  opId?: string;
};

export type TerminalOpen = {
  type: "terminal.open";
  terminalId: string;
  cols: number;
  rows: number;
  /** Optional cwd hint (server may ignore if PTY cwd is fixed). */
  cwd?: string;
  title?: string;
};

export type TerminalOpened = {
  type: "terminal.opened";
  terminalId: string;
  cols: number;
  rows: number;
  title?: string;
  /** Participant who opened the tab. */
  openedBy: string;
};

export type TerminalInput = {
  type: "terminal.input";
  terminalId: string;
  dataBase64: string;
};

export type TerminalOutput = {
  type: "terminal.output";
  terminalId: string;
  dataBase64: string;
};

export type TerminalResize = {
  type: "terminal.resize";
  terminalId: string;
  cols: number;
  rows: number;
};

export type TerminalClose = {
  type: "terminal.close";
  terminalId: string;
  reason?: TerminalCloseReason;
};

/** Join helpers typed for docs/examples (not separate wire types). */
export type JoinCodeAuth = Extract<AuthnProof, { method: "join_code" }>;

export type CreateOrJoinSuccess =
  | SessionCreated
  | SessionJoined
  | SessionResumed;

export function isJoinCodeAuth(auth: AuthnProof): auth is JoinCodeAuth {
  return auth.method === "join_code";
}

/** Narrow a message by `type` string. */
export type MessageType = WireMessage["type"];
