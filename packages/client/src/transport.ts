import { PROTOCOL_VERSION } from "@lobby/protocol";

export type Envelope = {
  v: number;
  id?: string;
  message: Record<string, unknown>;
};

export function encodeEnvelope(
  message: Record<string, unknown>,
  id?: string,
): string {
  const env: Envelope = { v: PROTOCOL_VERSION, message };
  if (id !== undefined) env.id = id;
  return JSON.stringify(env);
}

export function decodeEnvelope(raw: string): Envelope {
  const parsed = JSON.parse(raw) as Envelope;
  if (typeof parsed?.v !== "number" || typeof parsed?.message !== "object") {
    throw new Error("invalid envelope");
  }
  return parsed;
}

export function bytesToBase64(bytes: Uint8Array): string {
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s);
}

export function base64ToBytes(b64: string): Uint8Array {
  const s = atob(b64);
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}

export function newId(): string {
  return crypto.randomUUID();
}
