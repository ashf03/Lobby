import { spawn, type Subprocess } from "bun";

const HOST = "127.0.0.1";
const PORT = 17420; // avoid clashing with a manually running 7420
export const WS_URL = `ws://${HOST}:${PORT}/v0/ws`;
export const HEALTH_URL = `http://${HOST}:${PORT}/health`;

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
  const bin = `${import.meta.dir}/../../../target/debug/lobby-server`;
  const file = Bun.file(bin);
  const cmd = (await file.exists())
    ? [bin]
    : ["cargo", "run", "-q", "-p", "lobby-server"];

  const proc = spawn({
    cmd,
    cwd: `${import.meta.dir}/../../..`,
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
