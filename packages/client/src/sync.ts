import * as Y from "yjs";

import { DEFAULT_SYNC_FLUSH_DEBOUNCE_MS, docIdForPath } from "@lobby/protocol";

import { base64ToBytes, bytesToBase64 } from "./transport.js";

const CONTENT_KEY = "content";

export type SyncSend = (message: Record<string, unknown>) => void;

/**
 * Per-path Y.Doc map. Text lives in Y.Text("content") — matches lobby-sync tests.
 */
export class DocManager {
  private docs = new Map<string, Y.Doc>();
  private pending = new Map<string, Uint8Array[]>();
  private timers = new Map<string, ReturnType<typeof setTimeout>>();
  private applying = new Set<string>();
  private flushMs: number;

  constructor(
    private send: SyncSend,
    flushMs = DEFAULT_SYNC_FLUSH_DEBOUNCE_MS,
  ) {
    this.flushMs = flushMs;
  }

  getDoc(path: string): Y.Doc {
    const docId = docIdForPath(path);
    let doc = this.docs.get(docId);
    if (!doc) {
      doc = new Y.Doc();
      this.docs.set(docId, doc);
      doc.on("update", (update: Uint8Array, origin: unknown) => {
        if (origin === "remote" || this.applying.has(docId)) return;
        this.queueUpdate(docId, update);
      });
      // Catch up from server for this doc.
      this.requestCatchup(docId);
    }
    return doc;
  }

  getText(path: string): Y.Text {
    return this.getDoc(path).getText(CONTENT_KEY);
  }

  getString(path: string): string {
    return this.getText(path).toString();
  }

  /** Replace full local text (originates a Yjs update). */
  setString(path: string, text: string): void {
    const ytext = this.getText(path);
    const doc = this.getDoc(path);
    doc.transact(() => {
      ytext.delete(0, ytext.length);
      if (text.length > 0) ytext.insert(0, text);
    }, "local");
  }

  applyRemoteUpdate(docId: string, updateBase64: string): void {
    if (!updateBase64) return;
    const update = base64ToBytes(updateBase64);
    let doc = this.docs.get(docId);
    if (!doc) {
      doc = new Y.Doc();
      this.docs.set(docId, doc);
      doc.on("update", (u: Uint8Array, origin: unknown) => {
        if (origin === "remote" || this.applying.has(docId)) return;
        this.queueUpdate(docId, u);
      });
    }
    this.applying.add(docId);
    try {
      Y.applyUpdate(doc, update, "remote");
    } finally {
      this.applying.delete(docId);
    }
  }

  handleStep2(docId: string, updateBase64: string): void {
    this.applyRemoteUpdate(docId, updateBase64);
  }

  requestCatchup(docId: string): void {
    const doc = this.docs.get(docId);
    if (!doc) return;
    const sv = Y.encodeStateVector(doc);
    this.send({
      type: "sync.step1",
      docId,
      stateVectorBase64: bytesToBase64(sv),
    });
  }

  destroy(): void {
    for (const t of this.timers.values()) clearTimeout(t);
    this.timers.clear();
    this.pending.clear();
    for (const doc of this.docs.values()) doc.destroy();
    this.docs.clear();
  }

  private queueUpdate(docId: string, update: Uint8Array): void {
    const list = this.pending.get(docId) ?? [];
    list.push(update);
    this.pending.set(docId, list);
    if (this.timers.has(docId)) return;
    this.timers.set(
      docId,
      setTimeout(() => this.flush(docId), this.flushMs),
    );
  }

  private flush(docId: string): void {
    this.timers.delete(docId);
    const list = this.pending.get(docId);
    if (!list?.length) return;
    this.pending.delete(docId);
    const merged = Y.mergeUpdates(list);
    this.send({
      type: "sync.update",
      docId,
      updateBase64: bytesToBase64(merged),
    });
  }
}
