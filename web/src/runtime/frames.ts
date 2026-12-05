import type { AgentRef } from "../protocol/AgentRef";
import type { Message } from "../protocol/Message";

export const MESSAGE_FRAME = 1;
export const TERMINAL_FRAME = 2;
export const RUNNER_TERMINAL_FRAME = 3;
const ENV_LEN_BYTES = 2;
const TERMINAL_ID_BYTES = 8;

export type TerminalBytes = { terminal: AgentRef; bytes: Uint8Array };

export type Frame =
  | { kind: "message"; message: Message }
  | { kind: "terminal"; terminal: TerminalBytes }
  | { kind: "runner_terminal"; runner: number; terminal: TerminalBytes };

const encoder = new TextEncoder();
const decoder = new TextDecoder();
const utf8 = new TextDecoder("utf-8", { fatal: true });

export function encodeMessage(message: Message): Uint8Array {
  const json = encoder.encode(JSON.stringify(message));
  const frame = new Uint8Array(json.length + 1);
  frame[0] = MESSAGE_FRAME;
  frame.set(json, 1);
  return frame;
}

function readTerminalBytes(bytes: Uint8Array, offset: number): TerminalBytes | undefined {
  if (bytes.length < offset + ENV_LEN_BYTES + TERMINAL_ID_BYTES) return undefined;
  const view = new DataView(bytes.buffer, bytes.byteOffset + offset);
  const envLen = view.getUint16(0, false);
  const envStart = offset + ENV_LEN_BYTES;
  const idStart = envStart + envLen;
  if (bytes.length < idStart + TERMINAL_ID_BYTES) return undefined;
  let environment: string;
  try {
    environment = utf8.decode(bytes.subarray(envStart, idStart));
  } catch {
    return undefined;
  }
  const idView = new DataView(bytes.buffer, bytes.byteOffset + idStart, TERMINAL_ID_BYTES);
  const terminal = Number(idView.getBigUint64(0, false));
  return {
    terminal: { environment, terminal },
    bytes: bytes.slice(idStart + TERMINAL_ID_BYTES),
  };
}

export function decodeFrame(data: ArrayBuffer | Uint8Array): Frame | undefined {
  const bytes = data instanceof Uint8Array ? data : new Uint8Array(data);
  const kind = bytes[0];
  if (kind === MESSAGE_FRAME) {
    const message = JSON.parse(decoder.decode(bytes.subarray(1))) as Message;
    return { kind: "message", message };
  }
  if (kind === TERMINAL_FRAME) {
    const terminal = readTerminalBytes(bytes, 1);
    return terminal ? { kind: "terminal", terminal } : undefined;
  }
  if (kind === RUNNER_TERMINAL_FRAME && bytes.length >= 1 + TERMINAL_ID_BYTES) {
    const view = new DataView(bytes.buffer, bytes.byteOffset + 1, TERMINAL_ID_BYTES);
    const runner = Number(view.getBigUint64(0, false));
    const terminal = readTerminalBytes(bytes, 1 + TERMINAL_ID_BYTES);
    return terminal ? { kind: "runner_terminal", runner, terminal } : undefined;
  }
  return undefined;
}
