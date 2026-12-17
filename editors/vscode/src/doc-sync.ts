import type { LobbyClient, SessionInfo } from "@lobby/client";
import { capabilitiesFor } from "@lobby/protocol";
import * as vscode from "vscode";

import { shouldSkipSync, workspacePathForUri } from "./paths.js";

type BoundDoc = {
  path: string;
  ytext: ReturnType<LobbyClient["getText"]>;
  dispose: () => void;
  applying: number;
};

/**
 * Keeps open workspace text documents in sync with Lobby Yjs docs.
 */
export class DocSyncController implements vscode.Disposable {
  private readonly bounds = new Map<string, BoundDoc>();
  private readonly subs: vscode.Disposable[] = [];
  private readonly canEdit: boolean;

  constructor(
    private readonly client: LobbyClient,
    info: SessionInfo,
  ) {
    this.canEdit = capabilitiesFor(info.self.role).editDocuments;

    this.subs.push(
      vscode.workspace.onDidOpenTextDocument((doc) => this.bindDocument(doc)),
      vscode.workspace.onDidCloseTextDocument((doc) => this.unbindDocument(doc)),
      vscode.workspace.onDidChangeTextDocument((e) => this.onLocalChange(e)),
    );

    for (const doc of vscode.workspace.textDocuments) {
      this.bindDocument(doc);
    }
  }

  dispose(): void {
    for (const b of this.bounds.values()) b.dispose();
    this.bounds.clear();
    for (const s of this.subs) s.dispose();
    this.subs.length = 0;
  }

  private bindDocument(doc: vscode.TextDocument): void {
    if (doc.uri.scheme !== "file") return;
    const wpath = workspacePathForUri(doc.uri);
    if (!wpath || this.bounds.has(doc.uri.toString())) return;

    const skip = shouldSkipSync(wpath, Buffer.byteLength(doc.getText(), "utf8"));
    if (skip) return;

    const ytext = this.client.getText(wpath);
    const ydoc = this.client.getDoc(wpath);

    const applyRemote = () => {
      const bound = this.bounds.get(doc.uri.toString());
      if (!bound) return;
      const next = ytext.toString();
      if (doc.getText() === next) return;
      bound.applying += 1;
      const full = new vscode.Range(
        doc.positionAt(0),
        doc.positionAt(doc.getText().length),
      );
      const edit = new vscode.WorkspaceEdit();
      edit.replace(doc.uri, full, next);
      void vscode.workspace.applyEdit(edit).finally(() => {
        bound.applying = Math.max(0, bound.applying - 1);
      });
    };

    const observer = () => applyRemote();
    ytext.observe(observer);

    const onUpdate = (_u: Uint8Array, origin: unknown) => {
      if (origin === "remote") applyRemote();
    };
    ydoc.on("update", onUpdate);

    const bound: BoundDoc = {
      path: wpath,
      ytext,
      applying: 0,
      dispose: () => {
        ytext.unobserve(observer);
        ydoc.off("update", onUpdate);
      },
    };
    this.bounds.set(doc.uri.toString(), bound);

    // Seed empty CRDT from host/editor buffer, or pull remote into the editor.
    if (ytext.length === 0 && this.canEdit) {
      const local = doc.getText();
      if (local.length > 0) {
        ydoc.transact(() => {
          ytext.insert(0, local);
        }, "local");
      }
    } else if (ytext.length > 0 && doc.getText() !== ytext.toString()) {
      applyRemote();
    }
  }

  private unbindDocument(doc: vscode.TextDocument): void {
    const key = doc.uri.toString();
    const bound = this.bounds.get(key);
    if (!bound) return;
    bound.dispose();
    this.bounds.delete(key);
  }

  private onLocalChange(e: vscode.TextDocumentChangeEvent): void {
    if (!this.canEdit) return;
    if (e.document.uri.scheme !== "file") return;
    const bound = this.bounds.get(e.document.uri.toString());
    if (!bound || bound.applying > 0) return;
    if (e.contentChanges.length === 0) return;

    const ytext = bound.ytext;
    const ydoc = this.client.getDoc(bound.path);
    ydoc.transact(() => {
      // Apply in reverse so offsets stay valid.
      const changes = [...e.contentChanges].sort(
        (a, b) => b.rangeOffset - a.rangeOffset,
      );
      for (const change of changes) {
        if (change.rangeLength > 0) {
          ytext.delete(change.rangeOffset, change.rangeLength);
        }
        if (change.text.length > 0) {
          ytext.insert(change.rangeOffset, change.text);
        }
      }
    }, "local");
  }
}
