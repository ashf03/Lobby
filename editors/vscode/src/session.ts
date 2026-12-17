import { LobbyClient, type SessionInfo } from "@lobby/client";
import * as vscode from "vscode";
import WebSocket from "ws";

import { DocSyncController } from "./doc-sync.js";
import { PresenceUiController } from "./presence-ui.js";
import { SharedTerminalController } from "./shared-terminal.js";

// VS Code's Node may not expose global WebSocket; LobbyClient expects it.
(
  globalThis as unknown as { WebSocket: typeof WebSocket }
).WebSocket = WebSocket as unknown as typeof globalThis.WebSocket;

export class SessionController implements vscode.Disposable {
  private client: LobbyClient | null = null;
  private info: SessionInfo | null = null;
  private docSync: DocSyncController | null = null;
  private presenceUi: PresenceUiController | null = null;
  private sharedTerminal: SharedTerminalController | null = null;
  private peerCount = 1;
  private readonly status: vscode.StatusBarItem;

  constructor() {
    this.status = vscode.window.createStatusBarItem(
      vscode.StatusBarAlignment.Left,
      100,
    );
    this.status.command = "lobby.copyJoinCode";
    this.status.tooltip = "Lobby session — click to copy join code";
    this.refreshStatus();
  }

  get session(): SessionInfo | null {
    return this.info;
  }

  get isConnected(): boolean {
    return this.client !== null && this.info !== null;
  }

  dispose(): void {
    this.disconnect();
    this.status.dispose();
  }

  async startSession(): Promise<void> {
    if (this.isConnected) {
      const leave = await vscode.window.showWarningMessage(
        "Already in a Lobby session. Leave and start a new one?",
        "Leave & Start",
        "Cancel",
      );
      if (leave !== "Leave & Start") return;
      await this.leaveSession(false);
    }

    const folder = vscode.workspace.workspaceFolders?.[0];
    if (!folder) {
      void vscode.window.showErrorMessage(
        "Open a folder as the workspace root before starting a Lobby session.",
      );
      return;
    }

    const displayName = this.resolveDisplayName();
    const url = this.serverUrl();

    await vscode.window.withProgress(
      {
        location: vscode.ProgressLocation.Notification,
        title: "Lobby: starting session…",
      },
      async () => {
        const client = await LobbyClient.connect({
          url,
          displayName,
          clientLabel: "vscode",
        });
        this.bindClient(client);
        const info = await client.createSession({
          hostRootPath: folder.uri.fsPath,
        });
        this.info = info;
        this.startCollab(client, info);
        this.refreshStatus();
        await vscode.env.clipboard.writeText(info.session.joinCode);
        void vscode.window.showInformationMessage(
          `Lobby session started. Join code ${info.session.joinCode} copied to clipboard.`,
        );
      },
    );
  }

  async joinSession(): Promise<void> {
    if (this.isConnected) {
      const leave = await vscode.window.showWarningMessage(
        "Already in a Lobby session. Leave and join another?",
        "Leave & Join",
        "Cancel",
      );
      if (leave !== "Leave & Join") return;
      await this.leaveSession(false);
    }

    const joinCode = await vscode.window.showInputBox({
      title: "Join Lobby session",
      prompt: "Enter the join code from the host",
      placeHolder: "AB12CD",
      ignoreFocusOut: true,
      validateInput: (v) =>
        v.trim().length >= 4 ? undefined : "Enter a valid join code",
    });
    if (!joinCode) return;

    const folder = vscode.workspace.workspaceFolders?.[0];
    if (!folder) {
      void vscode.window.showErrorMessage(
        "Open a folder (ideally a copy of the host project) before joining.",
      );
      return;
    }

    const displayName = this.resolveDisplayName();
    const url = this.serverUrl();

    await vscode.window.withProgress(
      {
        location: vscode.ProgressLocation.Notification,
        title: "Lobby: joining session…",
      },
      async () => {
        const client = await LobbyClient.connect({
          url,
          displayName,
          clientLabel: "vscode",
        });
        this.bindClient(client);
        const info = await client.joinSession({
          joinCode: joinCode.trim().toUpperCase(),
        });
        this.info = info;
        this.startCollab(client, info);
        this.refreshStatus();
        void vscode.window.showInformationMessage(
          `Joined Lobby session ${info.session.joinCode} as ${info.self.role}.`,
        );
      },
    );
  }

  async leaveSession(showMessage = true): Promise<void> {
    if (!this.client) {
      if (showMessage) {
        void vscode.window.showInformationMessage("Not in a Lobby session.");
      }
      return;
    }
    try {
      this.client.leave();
    } catch {
      /* ignore */
    }
    this.disconnect();
    if (showMessage) {
      void vscode.window.showInformationMessage("Left Lobby session.");
    }
  }

  async copyJoinCode(): Promise<void> {
    const code = this.info?.session.joinCode;
    if (!code) {
      void vscode.window.showInformationMessage("Not in a Lobby session.");
      return;
    }
    await vscode.env.clipboard.writeText(code);
    void vscode.window.showInformationMessage(`Join code ${code} copied.`);
  }

  async openSharedTerminal(): Promise<void> {
    if (!this.sharedTerminal) {
      void vscode.window.showInformationMessage(
        "Join or start a Lobby session first.",
      );
      return;
    }
    await this.sharedTerminal.openSharedTerminal();
  }

  private startCollab(client: LobbyClient, info: SessionInfo): void {
    this.stopCollab();
    this.peerCount = 1;
    this.docSync = new DocSyncController(client, info);
    this.presenceUi = new PresenceUiController(client, info, (n) => {
      this.peerCount = Math.max(1, n);
      this.refreshStatus();
    });
    this.sharedTerminal = new SharedTerminalController(client, info);
  }

  private stopCollab(): void {
    this.docSync?.dispose();
    this.docSync = null;
    this.presenceUi?.dispose();
    this.presenceUi = null;
    this.sharedTerminal?.dispose();
    this.sharedTerminal = null;
  }

  private bindClient(client: LobbyClient): void {
    this.disconnect();
    this.client = client;
    client.on("sessionEnd", (reason) => {
      void vscode.window.showWarningMessage(
        `Lobby session ended${reason ? ` (${reason})` : ""}.`,
      );
      this.disconnect();
    });
    client.on("close", () => {
      if (this.client === client) {
        this.disconnect();
      }
    });
    client.on("error", (err) => {
      void vscode.window.showErrorMessage(`Lobby: ${err.message}`);
    });
    client.on("peerJoined", (p) => {
      void vscode.window.setStatusBarMessage(
        `Lobby: ${p.displayName} joined`,
        3000,
      );
    });
  }

  private disconnect(): void {
    this.stopCollab();
    if (this.client) {
      try {
        this.client.close();
      } catch {
        /* ignore */
      }
    }
    this.client = null;
    this.info = null;
    this.peerCount = 1;
    this.refreshStatus();
  }

  private refreshStatus(): void {
    if (this.info) {
      const peers =
        this.peerCount > 1 ? ` · ${this.peerCount}` : "";
      this.status.text = `$(radio-tower) Lobby: ${this.info.session.joinCode}${peers}`;
      this.status.show();
    } else {
      this.status.text = "$(radio-tower) Lobby";
      this.status.hide();
    }
  }

  private serverUrl(): string {
    return vscode.workspace
      .getConfiguration("lobby")
      .get<string>("serverUrl", "ws://127.0.0.1:7420/v0/ws");
  }

  private resolveDisplayName(): string {
    const configured = vscode.workspace
      .getConfiguration("lobby")
      .get<string>("displayName", "")
      .trim();
    if (configured) return configured;
    return (
      process.env.USER ||
      process.env.USERNAME ||
      "vscode-user"
    );
  }
}
