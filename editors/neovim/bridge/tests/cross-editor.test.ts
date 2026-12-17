/**
 * Automated cross-editor proof: VS Code path (@lobby/client direct) ↔
 * Neovim path (@lobby/neovim-bridge stdio RPC) against a live lobby-server.
 */
import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import type { Subprocess } from "bun";

import { LobbyClient } from "@lobby/client";

import {
  BridgeRpc,
  startLobbyServer,
  stopLobbyServer,
  WS_URL,
} from "./helpers.js";

describe("cross-editor: vscode client ↔ neovim bridge", () => {
  let server: Subprocess;

  beforeAll(async () => {
    server = await startLobbyServer();
  }, 180_000);

  afterAll(async () => {
    await stopLobbyServer(server);
  });

  test("join: vscode host + neovim bridge peer", async () => {
    const vscode = await LobbyClient.connect({
      url: WS_URL,
      displayName: "VSCodeHost",
      clientLabel: "vscode",
    });
    const created = await vscode.createSession({ hostRootPath: "/tmp" });

    const nvim = new BridgeRpc();
    await nvim.start();
    await nvim.request("connect", {
      url: WS_URL,
      displayName: "NeovimPeer",
    });
    const joined = (await nvim.request("joinSession", {
      joinCode: created.session.joinCode,
    })) as { session: { id: string }; self: { role: string } };

    expect(joined.session.id).toBe(created.session.id);
    expect(joined.self.role).toBe("editor");

    await nvim.close();
    vscode.close();
  });

  test("yjs sync both directions", async () => {
    const vscode = await LobbyClient.connect({
      url: WS_URL,
      displayName: "VSCode",
      clientLabel: "vscode",
      syncFlushMs: 10,
    });
    const created = await vscode.createSession({ hostRootPath: "/tmp" });

    const nvim = new BridgeRpc();
    await nvim.start();
    await nvim.request("connect", {
      url: WS_URL,
      displayName: "Neovim",
    });
    await nvim.request("joinSession", {
      joinCode: created.session.joinCode,
    });

    const path = "cross-editor.txt";
    let vscodeText = "";
    const vscodeBuf = vscode.bindBuffer(path, {
      onChange: (t) => {
        vscodeText = t;
      },
    });

    await nvim.request("bindDoc", { path, text: "" });

    const nvimGotVscode = nvim.waitForEvent(
      "docChange",
      (m) =>
        m.path === path &&
        typeof m.text === "string" &&
        (m.text as string).includes("from-vscode"),
    );

    vscode.getText(path).insert(0, "hello from-vscode");
    await nvimGotVscode;

    const nvimText = (
      [...(nvim.events.docChange ?? [])]
        .reverse()
        .find((m) => (m as { path?: string }).path === path) as { text: string }
    ).text;
    expect(nvimText).toContain("from-vscode");

    await nvim.request("setDocText", {
      path,
      text: `${nvimText}\nand from-neovim`,
    });

    const start = Date.now();
    while (
      !vscodeText.includes("from-neovim") &&
      Date.now() - start < 5000
    ) {
      await Bun.sleep(40);
    }
    expect(vscodeText).toContain("from-neovim");
    expect(vscodeText).toContain("from-vscode");

    vscodeBuf.dispose();
    await nvim.close();
    vscode.close();
  });

  test("presence: vscode → neovim bridge", async () => {
    const vscode = await LobbyClient.connect({
      url: WS_URL,
      displayName: "VSCode",
      clientLabel: "vscode",
    });
    const created = await vscode.createSession({ hostRootPath: "/tmp" });

    const nvim = new BridgeRpc();
    await nvim.start();
    await nvim.request("connect", {
      url: WS_URL,
      displayName: "Neovim",
    });
    await nvim.request("joinSession", {
      joinCode: created.session.joinCode,
    });

    const got = nvim.waitForEvent("presence", (m) => {
      const p = m.presence as { displayName?: string; activePath?: string };
      return p?.displayName === "VSCode" && p?.activePath === "src/cross.ts";
    });

    vscode.updatePresence({
      displayName: "VSCode",
      activePath: "src/cross.ts",
    });

    await expect(got).resolves.toBeTruthy();

    await nvim.close();
    vscode.close();
  });

  test("shared terminal: neovim opens, vscode sees output", async () => {
    const vscode = await LobbyClient.connect({
      url: WS_URL,
      displayName: "VSCode",
      clientLabel: "vscode",
    });
    const created = await vscode.createSession({ hostRootPath: "/tmp" });

    const nvim = new BridgeRpc();
    await nvim.start();
    await nvim.request("connect", {
      url: WS_URL,
      displayName: "Neovim",
    });
    await nvim.request("joinSession", {
      joinCode: created.session.joinCode,
    });

    const openedOnVscode = new Promise<string>((resolve) => {
      vscode.on("terminalOpened", (id) => resolve(id));
    });

    const opened = (await nvim.request("openTerminal", {
      cols: 80,
      rows: 24,
      title: "cross",
    })) as { terminalId: string };

    const vscodeTermId = await Promise.race([
      openedOnVscode,
      Bun.sleep(5000).then(() => {
        throw new Error("vscode did not see terminalOpened");
      }),
    ]);
    expect(vscodeTermId).toBe(opened.terminalId);

    const vscodeChunks: string[] = [];
    const handle = vscode.attachTerminal(opened.terminalId);
    handle.onData((data) => {
      vscodeChunks.push(new TextDecoder().decode(data));
    });

    await Bun.sleep(400);
    await nvim.request("terminalInput", {
      terminalId: opened.terminalId,
      data: "echo lobby-cross-editor-ok\n",
    });

    const start = Date.now();
    while (
      !vscodeChunks.join("").includes("lobby-cross-editor-ok") &&
      Date.now() - start < 8000
    ) {
      await Bun.sleep(100);
    }
    expect(vscodeChunks.join("")).toContain("lobby-cross-editor-ok");

    await nvim.request("terminalClose", { terminalId: opened.terminalId });
    await nvim.close();
    vscode.close();
  });
});
