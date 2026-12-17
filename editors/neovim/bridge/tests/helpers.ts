import { spawn, type Subprocess } from "bun";
import { resolve } from "node:path";

const HOST = "127.0.0.1";
/** Separate from packages/client integration (17420) for parallel runs. */
const PORT = 17421;
export const WS_URL = `ws://${HOST}:${PORT}/v0/ws`;
export const HEALTH_URL = `http://${HOST}:${PORT}/health`;

const REPO_ROOT = resolve(import.meta.dir, "../../../..");
const BRIDGE_BIN = resolve(import.meta.dir, "../dist/main.cjs");

export async function waitForHealth(timeoutMs = 30_000): Promise<void> {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(HEALTH_URL);
      if (res.ok) return;
    } catch {
      /* retry */
    }
    await Bun.sleep(200);
  }
  throw new Error("lobby-server health check timed out");
}

export async function startLobbyServer(): Promise<Subprocess> {
  const bin = `${REPO_ROOT}/target/debug/lobby-server`;
  const file = Bun.file(bin);
  const cmd = (await file.exists())
    ? [bin]
    : ["cargo", "run", "-q", "-p", "lobby-server"];

  const proc = spawn({
    cmd,
    cwd: REPO_ROOT,
    env: {
      ...process.env,
      LOBBY_HOST: HOST,
      LOBBY_PORT: String(PORT),
      LOBBY_LOG_LEVEL: "error",
      LOBBY_PTY_MODE: "local",
      LOBBY_PTY_CWD: "/tmp",
    },
    stdout: "pipe",
    stderr: "pipe",
  });

  try {
    await waitForHealth(cmd[0] === "cargo" ? 120_000 : 30_000);
  } catch (e) {
    proc.kill();
    throw e;
  }
  return proc;
}

export async function stopLobbyServer(proc: Subprocess): Promise<void> {
  proc.kill();
  try {
    await proc.exited;
  } catch {
    /* ignore */
  }
}

export async function ensureBridgeBuilt(): Promise<void> {
  if (await Bun.file(BRIDGE_BIN).exists()) return;
  const build = spawn({
    cmd: ["bun", "run", "--filter", "@lobby/neovim-bridge", "build"],
    cwd: REPO_ROOT,
    stdout: "inherit",
    stderr: "inherit",
  });
  const code = await build.exited;
  if (code !== 0) throw new Error("failed to build @lobby/neovim-bridge");
}

type Pending = {
  resolve: (v: unknown) => void;
  reject: (e: Error) => void;
};

/**
 * Drives the Neovim stdio bridge the same way Lua does (JSON lines).
 */
export class BridgeRpc {
  private proc: Subprocess | null = null;
  private nextId = 1;
  private pending = new Map<number, Pending>();
  private buf = "";
  private ready = false;
  readonly events: Record<string, unknown[]> = {};

  async start(): Promise<void> {
    await ensureBridgeBuilt();
    this.proc = spawn({
      cmd: ["node", BRIDGE_BIN],
      cwd: REPO_ROOT,
      stdin: "pipe",
      stdout: "pipe",
      stderr: "pipe",
    });

    void this.readStdout();
    void this.readStderr();

    const start = Date.now();
    while (!this.ready && Date.now() - start < 5000) {
      await Bun.sleep(20);
    }
    if (!this.ready) throw new Error("neovim bridge did not emit ready");
  }

  private async readStdout(): Promise<void> {
    const stdout = this.proc?.stdout;
    if (!stdout || typeof stdout === "number") return;
    const reader = stdout.getReader();
    const decoder = new TextDecoder();
    try {
      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        this.buf += decoder.decode(value, { stream: true });
        let nl: number;
        while ((nl = this.buf.indexOf("\n")) >= 0) {
          const line = this.buf.slice(0, nl).trim();
          this.buf = this.buf.slice(nl + 1);
          if (!line) continue;
          this.onLine(line);
        }
      }
    } catch {
      /* closed */
    }
  }

  private async readStderr(): Promise<void> {
    const stderr = this.proc?.stderr;
    if (!stderr || typeof stderr === "number") return;
    const reader = stderr.getReader();
    const decoder = new TextDecoder();
    try {
      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        const text = decoder.decode(value);
        if (text.trim()) {
          // Keep for debugging failed runs
          const list = (this.events.stderr ??= []);
          list.push(text);
        }
      }
    } catch {
      /* closed */
    }
  }

  private onLine(line: string): void {
    let msg: Record<string, unknown>;
    try {
      msg = JSON.parse(line) as Record<string, unknown>;
    } catch {
      return;
    }
    if (msg.event === "ready") {
      this.ready = true;
    }
    if (typeof msg.id === "number" && typeof msg.ok === "boolean") {
      const p = this.pending.get(msg.id);
      if (p) {
        this.pending.delete(msg.id);
        if (msg.ok) p.resolve(msg.result);
        else p.reject(new Error(String(msg.error ?? "bridge error")));
      }
      return;
    }
    if (typeof msg.event === "string") {
      const list = (this.events[msg.event] ??= []);
      list.push(msg);
    }
  }

  request(method: string, params: Record<string, unknown> = {}): Promise<unknown> {
    if (!this.proc?.stdin || typeof this.proc.stdin === "number") {
      return Promise.reject(new Error("bridge stdin not available"));
    }
    const id = this.nextId++;
    const payload = JSON.stringify({ id, method, params }) + "\n";
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.proc!.stdin.write(payload);
      setTimeout(() => {
        if (this.pending.has(id)) {
          this.pending.delete(id);
          reject(new Error(`bridge timeout: ${method}`));
        }
      }, 15_000);
    });
  }

  waitForEvent(
    event: string,
    pred: (msg: Record<string, unknown>) => boolean,
    timeoutMs = 8000,
  ): Promise<Record<string, unknown>> {
    const start = Date.now();
    return new Promise((resolve, reject) => {
      const tick = () => {
        const list = this.events[event] ?? [];
        for (const raw of list) {
          const msg = raw as Record<string, unknown>;
          if (pred(msg)) {
            resolve(msg);
            return;
          }
        }
        if (Date.now() - start >= timeoutMs) {
          reject(new Error(`timeout waiting for event ${event}`));
          return;
        }
        setTimeout(tick, 40);
      };
      tick();
    });
  }

  async close(): Promise<void> {
    try {
      await this.request("close", {});
    } catch {
      /* ignore */
    }
    this.proc?.kill();
    try {
      await this.proc?.exited;
    } catch {
      /* ignore */
    }
    this.proc = null;
  }
}
