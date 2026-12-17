/** Session client SDK (Yjs lands here next). */

export { PROTOCOL_VERSION } from "@lobby/protocol";

export type LobbyClientOptions = {
  url: string;
  sessionCode?: string;
};

export function createLobbyClient(_options: LobbyClientOptions): {
  status: "stub";
} {
  return { status: "stub" };
}
