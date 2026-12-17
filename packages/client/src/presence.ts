import type { Presence, PresencePatch } from "@lobby/protocol";

export type PresenceListener = (presence: Presence) => void;
export type PresenceStateListener = (peers: Presence[]) => void;

export class PresenceMap {
  private peers = new Map<string, Presence>();
  private listeners = new Set<PresenceListener>();
  private stateListeners = new Set<PresenceStateListener>();

  list(): Presence[] {
    return [...this.peers.values()];
  }

  get(participantId: string): Presence | undefined {
    return this.peers.get(participantId);
  }

  setState(peers: Presence[]): void {
    this.peers.clear();
    for (const p of peers) this.peers.set(p.participantId, p);
    for (const l of this.stateListeners) l(this.list());
  }

  upsert(presence: Presence): void {
    this.peers.set(presence.participantId, presence);
    for (const l of this.listeners) l(presence);
  }

  remove(participantId: string): void {
    this.peers.delete(participantId);
  }

  onPeer(listener: PresenceListener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  onState(listener: PresenceStateListener): () => void {
    this.stateListeners.add(listener);
    return () => this.stateListeners.delete(listener);
  }
}

export function normalizePatch(patch: PresencePatch): PresencePatch {
  return { ...patch };
}
