/** Wire protocol types and versioning. */

export const PROTOCOL_VERSION = 0 as const;

export type ProtocolVersion = typeof PROTOCOL_VERSION;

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
