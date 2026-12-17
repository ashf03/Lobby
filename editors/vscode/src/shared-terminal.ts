import type { LobbyClient, SessionInfo, TerminalHandle } from "@lobby/client";
import { capabilitiesFor } from "@lobby/protocol";
import * as vscode from "vscode";

/**
 * Bridges VS Code Pseudoterminals to Lobby shared PTYs.
 */
export class SharedTerminalController implements vscode.Disposable {
  private readonly unsubs: Array<() => void> = [];
  private readonly localIds = new Set<string>();
  private readonly terminals = new Map<string, vscode.Terminal>();
  private readonly canWrite: boolean;
  private disposed = false;

  constructor(
    private readonly client: LobbyClient,
    info: SessionInfo,
  ) {
    this.canWrite = capabilitiesFor(info.self.role).writeTerminal;

    this.unsubs.push(
      client.on("terminalOpened", (terminalId, meta) => {
        if (this.disposed || this.localIds.has(terminalId)) return;
        if (this.terminals.has(terminalId)) return;
        this.attachUi(terminalId, meta.title ?? "Lobby Terminal", false);
      }),
      client.on("terminalClosed", (terminalId) => {
        const t = this.terminals.get(terminalId);
        if (t) {
          t.dispose();
          this.terminals.delete(terminalId);
        }
        this.localIds.delete(terminalId);
      }),
    );
  }

  dispose(): void {
    this.disposed = true;
    for (const u of this.unsubs) u();
    this.unsubs.length = 0;
    for (const t of this.terminals.values()) t.dispose();
    this.terminals.clear();
    this.localIds.clear();
  }

  async openSharedTerminal(): Promise<void> {
    if (!this.canWrite) {
      void vscode.window.showWarningMessage(
        "Your role cannot open shared terminals (viewers are observe-only).",
      );
      return;
    }
    const folder = vscode.workspace.workspaceFolders?.[0];
    const handle = this.client.openTerminal({
      cols: 80,
      rows: 24,
      cwd: folder?.uri.fsPath,
      title: "Lobby",
    });
    this.localIds.add(handle.id);
    this.attachUi(handle.id, "Lobby Terminal", true, handle);
  }

  private attachUi(
    terminalId: string,
    name: string,
    openedLocally: boolean,
    existing?: TerminalHandle,
  ): void {
    const handle = existing ?? this.client.attachTerminal(terminalId);
    const pty = new LobbyPseudoTerminal(handle, this.canWrite);
    const term = vscode.window.createTerminal({
      name: openedLocally ? name : `${name} (remote)`,
      pty,
    });
    this.terminals.set(terminalId, term);
    term.show();

    handle.onClose(() => {
      this.terminals.delete(terminalId);
      this.localIds.delete(terminalId);
      pty.notifyClosed();
    });
  }
}

class LobbyPseudoTerminal implements vscode.Pseudoterminal {
  private readonly writeEmitter = new vscode.EventEmitter<string>();
  private readonly closeEmitter = new vscode.EventEmitter<number | void>();
  private readonly unsubs: Array<() => void> = [];
  private closed = false;

  readonly onDidWrite = this.writeEmitter.event;
  readonly onDidClose = this.closeEmitter.event;

  constructor(
    private readonly handle: TerminalHandle,
    private readonly canWrite: boolean,
  ) {}

  open(_initialDimensions: vscode.TerminalDimensions | undefined): void {
    this.unsubs.push(
      this.handle.onData((data) => {
        this.writeEmitter.fire(new TextDecoder().decode(data));
      }),
    );
    if (_initialDimensions) {
      this.handle.resize(_initialDimensions.columns, _initialDimensions.rows);
    }
  }

  close(): void {
    if (this.closed) return;
    this.closed = true;
    for (const u of this.unsubs) u();
    this.unsubs.length = 0;
    try {
      this.handle.close();
    } catch {
      /* ignore */
    }
  }

  handleInput(data: string): void {
    if (!this.canWrite) return;
    this.handle.write(data);
  }

  setDimensions(dimensions: vscode.TerminalDimensions): void {
    this.handle.resize(dimensions.columns, dimensions.rows);
  }

  notifyClosed(): void {
    if (this.closed) return;
    this.closed = true;
    for (const u of this.unsubs) u();
    this.unsubs.length = 0;
    this.closeEmitter.fire(0);
  }
}
