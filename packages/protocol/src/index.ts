/** Wire protocol types and versioning. */

export { PROTOCOL_VERSION, type ProtocolVersion } from "./version.js";

export {
  DEFAULT_JOIN_ROLE,
  capabilitiesFor,
  type JoinCode,
  type Participant,
  type ParticipantId,
  type Session,
  type SessionCapabilities,
  type SessionId,
  type SessionRole,
  type SessionState,
} from "./session.js";

export {
  DEFAULT_WORKSPACE_IGNORE_GLOBS,
  DEFAULT_WORKSPACE_MODE,
  type HostPath,
  type Workspace,
  type WorkspaceId,
  type WorkspaceMode,
  type WorkspacePath,
} from "./workspace.js";

export {
  DEFAULT_TRANSPORT,
  WIRE_PATH,
  type TransportKind,
} from "./transport.js";

export {
  DEFAULT_AUTHN_METHOD,
  TERMINAL_POLICY_V0,
  roleAllows,
  type AuthnMethod,
  type AuthnProof,
  type AuthzAction,
} from "./auth.js";

export {
  DEFAULT_SESSION_IDLE_SECS,
  DEFAULT_SESSION_MAX_AGE_SECS,
  HEARTBEAT_INTERVAL_MS,
  HEARTBEAT_TIMEOUT_MS,
  RECONNECT_GRACE_SECS,
  type ReconnectToken,
} from "./keepalive.js";

export {
  clearCaretFields,
  type DocLineCol,
  type DocOffset,
  type Presence,
  type PresenceCursor,
  type PresencePatch,
  type PresenceSelection,
} from "./presence.js";

export {
  isJoinCodeAuth,
  type CreateOrJoinSuccess,
  type Envelope,
  type ErrorCode,
  type ErrorMessage,
  type Hello,
  type HelloErr,
  type HelloOk,
  type JoinCodeAuth,
  type MessageType,
  type PeerJoined,
  type PeerLeft,
  type PeerRoleChanged,
  type Ping,
  type Pong,
  type PresencePeer,
  type PresenceState as PresenceStateMessage,
  type PresenceUpdate,
  type SessionCreate,
  type SessionCreated,
  type SessionEnd,
  type SessionJoin,
  type SessionJoined,
  type SessionLeave,
  type SessionReconnect,
  type SessionResumed,
  type SessionState as SessionStateMessage,
  type SyncUpdate,
  type TerminalClose,
  type TerminalInput,
  type TerminalOpen,
  type TerminalOutput,
  type WireMessage,
} from "./messages.js";
