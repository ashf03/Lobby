/** Bump only on breaking wire changes. */
export const PROTOCOL_VERSION = 0 as const;

export type ProtocolVersion = typeof PROTOCOL_VERSION;
