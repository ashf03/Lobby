import * as vscode from "vscode";

import { SessionController } from "./session.js";

let sessions: SessionController | undefined;

export function activate(context: vscode.ExtensionContext): void {
  sessions = new SessionController();

  context.subscriptions.push(
    sessions,
    vscode.commands.registerCommand("lobby.startSession", () =>
      sessions!.startSession().catch(showErr),
    ),
    vscode.commands.registerCommand("lobby.joinSession", () =>
      sessions!.joinSession().catch(showErr),
    ),
    vscode.commands.registerCommand("lobby.leaveSession", () =>
      sessions!.leaveSession().catch(showErr),
    ),
    vscode.commands.registerCommand("lobby.copyJoinCode", () =>
      sessions!.copyJoinCode().catch(showErr),
    ),
    vscode.commands.registerCommand("lobby.openSharedTerminal", () =>
      sessions!.openSharedTerminal().catch(showErr),
    ),
  );
}

export function deactivate(): void {
  sessions?.dispose();
  sessions = undefined;
}

function showErr(err: unknown): void {
  const message = err instanceof Error ? err.message : String(err);
  void vscode.window.showErrorMessage(`Lobby: ${message}`);
}
