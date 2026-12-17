import { newId, base64ToBytes, bytesToBase64 } from "./transport.js";
import type { OpenTerminalOptions } from "./types.js";

export type TerminalSend = (message: Record<string, unknown>) => void;

export type TerminalHandle = {
  id: string;
  write: (data: string | Uint8Array) => void;
  resize: (cols: number, rows: number) => void;
  close: () => void;
  onData: (cb: (data: Uint8Array) => void) => () => void;
  onClose: (cb: (reason?: string) => void) => () => void;
};

export class TerminalManager {
  private handles = new Map<
    string,
    {
      data: Set<(data: Uint8Array) => void>;
      close: Set<(reason?: string) => void>;
    }
  >();

  constructor(private send: TerminalSend) {}

  open(opts: OpenTerminalOptions = {}): TerminalHandle {
    const id = opts.terminalId ?? newId();
    const cols = opts.cols ?? 80;
    const rows = opts.rows ?? 24;
    this.handles.set(id, { data: new Set(), close: new Set() });
    this.send({
      type: "terminal.open",
      terminalId: id,
      cols,
      rows,
      cwd: opts.cwd,
      title: opts.title,
    });
    return this.wrap(id);
  }

  /** Attach listeners for a terminal opened by a peer (or restore after opened event). */
  attach(terminalId: string): TerminalHandle {
    if (!this.handles.has(terminalId)) {
      this.handles.set(terminalId, { data: new Set(), close: new Set() });
    }
    return this.wrap(terminalId);
  }

  handleOutput(terminalId: string, dataBase64: string): void {
    const h = this.handles.get(terminalId);
    if (!h) return;
    const data = base64ToBytes(dataBase64);
    for (const cb of h.data) cb(data);
  }

  handleClosed(terminalId: string, reason?: string): void {
    const h = this.handles.get(terminalId);
    if (!h) return;
    for (const cb of h.close) cb(reason);
    this.handles.delete(terminalId);
  }

  destroy(): void {
    this.handles.clear();
  }

  private wrap(id: string): TerminalHandle {
    return {
      id,
      write: (data) => {
        const bytes =
          typeof data === "string" ? new TextEncoder().encode(data) : data;
        this.send({
          type: "terminal.input",
          terminalId: id,
          dataBase64: bytesToBase64(bytes),
        });
      },
      resize: (cols, rows) => {
        this.send({
          type: "terminal.resize",
          terminalId: id,
          cols,
          rows,
        });
      },
      close: () => {
        this.send({ type: "terminal.close", terminalId: id, reason: "client" });
      },
      onData: (cb) => {
        const h = this.handles.get(id);
        if (!h) return () => {};
        h.data.add(cb);
        return () => h.data.delete(cb);
      },
      onClose: (cb) => {
        const h = this.handles.get(id);
        if (!h) return () => {};
        h.close.add(cb);
        return () => h.close.delete(cb);
      },
    };
  }
}
