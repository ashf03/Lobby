import { afterAll, beforeAll, describe, expect, test } from "bun:test";
import type { Subprocess } from "bun";

import { LobbyClient } from "../src/index.js";
import { startLobbyServer, stopLobbyServer, WS_URL } from "./helpers.js";

describe("lobby-client vs lobby-server", () => {
  let proc: Subprocess;

  beforeAll(async () => {
    proc = await startLobbyServer();
  }, 180_000);

  afterAll(async () => {
    await stopLobbyServer(proc);
  });

  test("create + join session", async () => {
    const host = await LobbyClient.connect({
      url: WS_URL,
      displayName: "Host",
      clientLabel: "test-host",
    });
    const created = await host.createSession({ hostRootPath: "/tmp" });
    expect(created.session.joinCode.length).toBeGreaterThan(0);
    expect(created.self.role).toBe("host");

    const peer = await LobbyClient.connect({
      url: WS_URL,
      displayName: "Peer",
      clientLabel: "test-peer",
    });
    const joined = await peer.joinSession({
      joinCode: created.session.joinCode,
    });
    expect(joined.self.role).toBe("editor");
    expect(joined.session.id).toBe(created.session.id);

    peer.close();
    host.close();
  });

  test("presence fan-out", async () => {
    const host = await LobbyClient.connect({
      url: WS_URL,
      displayName: "Host",
    });
    const created = await host.createSession({ hostRootPath: "/tmp" });

    const peer = await LobbyClient.connect({
      url: WS_URL,
      displayName: "Peer",
    });
    await peer.joinSession({ joinCode: created.session.joinCode });

    const got = new Promise<string>((resolve) => {
      peer.on("presence", (p) => {
        if (p.activePath === "src/a.ts") resolve(p.displayName);
      });
    });

    host.updatePresence({
      displayName: "Host",
      activePath: "src/a.ts",
    });

    await expect(got).resolves.toBe("Host");
    peer.close();
    host.close();
  });

  test("yjs buffer sync between two clients", async () => {
    const host = await LobbyClient.connect({
      url: WS_URL,
      displayName: "Host",
      syncFlushMs: 10,
    });
    const created = await host.createSession({ hostRootPath: "/tmp" });

    const peer = await LobbyClient.connect({
      url: WS_URL,
      displayName: "Peer",
      syncFlushMs: 10,
    });
    await peer.joinSession({ joinCode: created.session.joinCode });

    const path = "hello.txt";
    let peerText = "";
    const peerBuf = peer.bindBuffer(path, {
      onChange: (t) => {
        peerText = t;
      },
    });

    host.bindBuffer(path, { onChange: () => {} });
    host.getText(path).insert(0, "hello lobby");

    const start = Date.now();
    while (!peerText.includes("hello lobby") && Date.now() - start < 5000) {
      await Bun.sleep(50);
    }
    expect(peerText).toContain("hello lobby");

    peerBuf.dispose();
    peer.close();
    host.close();
  });

  test("terminal open + output", async () => {
    const host = await LobbyClient.connect({
      url: WS_URL,
      displayName: "Host",
    });
    await host.createSession({ hostRootPath: "/tmp" });

    const term = host.openTerminal({ cols: 80, rows: 24, title: "test" });
    const chunks: string[] = [];
    term.onData((data) => {
      chunks.push(new TextDecoder().decode(data));
    });

    // Wait for shell banner / prompt noise
    await Bun.sleep(500);
    term.write("echo lobby-pty-ok\n");

    const start = Date.now();
    while (
      !chunks.join("").includes("lobby-pty-ok") &&
      Date.now() - start < 8000
    ) {
      await Bun.sleep(100);
    }
    expect(chunks.join("")).toContain("lobby-pty-ok");

    term.close();
    host.close();
  });
});
