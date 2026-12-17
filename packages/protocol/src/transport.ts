/**
 * Transport choices for the Lobby wire protocol.
 *
 * MVP carries framed JSON (or CBOR later) over WebSocket.
 * QUIC / WebTransport is reserved as an alternate carrier with the same messages.
 */

export type TransportKind = "websocket" | "webtransport";

/** Default and required carrier for v0 clients. */
export const DEFAULT_TRANSPORT: TransportKind = "websocket";

/**
 * WebSocket URL path on the session server.
 * Full URL: `ws(s)://{LOBBY_HOST}:{LOBBY_PORT}{WIRE_PATH}`
 */
export const WIRE_PATH = "/v0/ws" as const;
