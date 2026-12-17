import type { LobbyClient, SessionInfo } from "@lobby/client";
import type { Presence } from "@lobby/protocol";
import * as vscode from "vscode";

import { workspacePathForUri } from "./paths.js";

const PRESENCE_FLUSH_MS = 50;

/**
 * Publishes local caret/selection and renders remote cursors + name tags.
 */
export class PresenceUiController implements vscode.Disposable {
  private readonly subs: vscode.Disposable[] = [];
  private readonly unsubs: Array<() => void> = [];
  private readonly decorationTypes = new Map<
    string,
    vscode.TextEditorDecorationType
  >();
  private peers = new Map<string, Presence>();
  private flushTimer: ReturnType<typeof setTimeout> | null = null;
  private readonly selfId: string;

  constructor(
    private readonly client: LobbyClient,
    info: SessionInfo,
    private readonly onPeerCount?: (n: number) => void,
  ) {
    this.selfId = info.self.id;

    this.subs.push(
      vscode.window.onDidChangeTextEditorSelection((e) => {
        if (e.textEditor === vscode.window.activeTextEditor) {
          this.schedulePresencePublish(e.textEditor);
        }
      }),
      vscode.window.onDidChangeActiveTextEditor((ed) => {
        if (ed) this.schedulePresencePublish(ed);
        else this.publishBlur();
      }),
    );

    this.unsubs.push(
      client.on("presenceState", (list) => {
        this.peers.clear();
        for (const p of list) {
          if (p.participantId !== this.selfId) {
            this.peers.set(p.participantId, p);
          }
        }
        this.renderAll();
        this.onPeerCount?.(this.peers.size + 1);
      }),
      client.on("presence", (p) => {
        if (p.participantId === this.selfId) return;
        this.peers.set(p.participantId, p);
        this.renderAll();
        this.onPeerCount?.(this.peers.size + 1);
      }),
      client.on("peerLeft", (id) => {
        this.peers.delete(id);
        this.clearDecoration(id);
        this.onPeerCount?.(this.peers.size + 1);
      }),
      client.on("peerJoined", () => {
        this.onPeerCount?.(this.peers.size + 1);
      }),
    );

    // Initial publish + peer count (self alone until presence.state).
    const ed = vscode.window.activeTextEditor;
    if (ed) this.schedulePresencePublish(ed);
    this.onPeerCount?.(1);
  }

  dispose(): void {
    if (this.flushTimer) clearTimeout(this.flushTimer);
    for (const u of this.unsubs) u();
    this.unsubs.length = 0;
    for (const s of this.subs) s.dispose();
    this.subs.length = 0;
    for (const d of this.decorationTypes.values()) d.dispose();
    this.decorationTypes.clear();
    this.peers.clear();
  }

  private schedulePresencePublish(editor: vscode.TextEditor): void {
    if (this.flushTimer) clearTimeout(this.flushTimer);
    this.flushTimer = setTimeout(() => {
      this.flushTimer = null;
      this.publishEditor(editor);
    }, PRESENCE_FLUSH_MS);
  }

  private publishEditor(editor: vscode.TextEditor): void {
    const wpath = workspacePathForUri(editor.document.uri);
    if (!wpath) {
      this.publishBlur();
      return;
    }
    const sel = editor.selection;
    const anchor = editor.document.offsetAt(sel.anchor);
    const head = editor.document.offsetAt(sel.active);
    this.client.updatePresence({
      displayName: this.client.displayName,
      activePath: wpath,
      cursor: {
        path: wpath,
        offset: head,
        line: sel.active.line,
        column: sel.active.character,
      },
      selection: {
        path: wpath,
        anchorOffset: anchor,
        headOffset: head,
        anchorLine: sel.anchor.line,
        anchorColumn: sel.anchor.character,
        headLine: sel.active.line,
        headColumn: sel.active.character,
      },
    });
  }

  private publishBlur(): void {
    this.client.updatePresence({
      displayName: this.client.displayName,
      activePath: null,
      cursor: null,
      selection: null,
    });
  }

  private renderAll(): void {
    const editors = vscode.window.visibleTextEditors;
    for (const editor of editors) {
      const wpath = workspacePathForUri(editor.document.uri);
      if (!wpath) continue;
      this.renderEditor(editor, wpath);
    }
  }

  private renderEditor(editor: vscode.TextEditor, wpath: string): void {
    const byPeer = new Map<string, vscode.DecorationOptions[]>();

    for (const p of this.peers.values()) {
      if (p.activePath !== wpath && p.cursor?.path !== wpath) continue;
      const color = p.color || "#4FC3F7";
      const opts: vscode.DecorationOptions[] = [];

      if (p.selection && p.selection.path === wpath) {
        const start = Math.min(p.selection.anchorOffset, p.selection.headOffset);
        const end = Math.max(p.selection.anchorOffset, p.selection.headOffset);
        if (end > start) {
          opts.push({
            range: new vscode.Range(
              editor.document.positionAt(start),
              editor.document.positionAt(end),
            ),
            hoverMessage: `${p.displayName} selection`,
          });
        }
      }

      if (p.cursor && p.cursor.path === wpath) {
        const pos = editor.document.positionAt(
          Math.min(p.cursor.offset, editor.document.getText().length),
        );
        opts.push({
          range: new vscode.Range(pos, pos),
          renderOptions: {
            after: {
              contentText: ` ${p.displayName}`,
              color,
              margin: "0 0 0 6px",
              fontStyle: "italic",
            },
          },
          hoverMessage: p.displayName,
        });
      }

      if (opts.length) byPeer.set(p.participantId, opts);
    }

    // Clear peers not in this file, then set.
    for (const [id, dtype] of this.decorationTypes) {
      if (!byPeer.has(id)) {
        editor.setDecorations(dtype, []);
      }
    }
    for (const [id, opts] of byPeer) {
      const color = this.peers.get(id)?.color || "#4FC3F7";
      const dtype = this.decorationTypeFor(id, color);
      editor.setDecorations(dtype, opts);
    }
  }

  private decorationTypeFor(
    participantId: string,
    color: string,
  ): vscode.TextEditorDecorationType {
    let dtype = this.decorationTypes.get(participantId);
    if (dtype) return dtype;
    dtype = vscode.window.createTextEditorDecorationType({
      backgroundColor: hexAlpha(color, 0.25),
      borderColor: color,
      borderWidth: "0 0 0 2px",
      borderStyle: "solid",
      overviewRulerColor: color,
      overviewRulerLane: vscode.OverviewRulerLane.Right,
    });
    this.decorationTypes.set(participantId, dtype);
    return dtype;
  }

  private clearDecoration(participantId: string): void {
    const dtype = this.decorationTypes.get(participantId);
    if (!dtype) return;
    for (const editor of vscode.window.visibleTextEditors) {
      editor.setDecorations(dtype, []);
    }
    dtype.dispose();
    this.decorationTypes.delete(participantId);
  }
}

function hexAlpha(hex: string, alpha: number): string {
  const m = /^#?([0-9a-fA-F]{6})$/.exec(hex.trim());
  if (!m) return `rgba(79, 195, 247, ${alpha})`;
  const n = parseInt(m[1], 16);
  const r = (n >> 16) & 255;
  const g = (n >> 8) & 255;
  const b = n & 255;
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}
