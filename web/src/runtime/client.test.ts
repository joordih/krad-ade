import { describe, expect, it } from "vitest";
import runtimeProtocol from "../../../sdk/schema/krad-runtime-protocol.json";
import type { Message } from "../protocol/Message";
import { incompatibility, PROTOCOL_REVISION, RuntimeClient, type SocketLike } from "./client";
import { decodeFrame, encodeMessage, RUNNER_TERMINAL_FRAME, TERMINAL_FRAME } from "./frames";

function terminalFrame(env: string, terminal: number, payload: number[]): Uint8Array {
  const envBytes = new TextEncoder().encode(env);
  const frame = new Uint8Array(1 + 2 + envBytes.length + 8 + payload.length);
  frame[0] = TERMINAL_FRAME;
  const view = new DataView(frame.buffer);
  view.setUint16(1, envBytes.length, false);
  frame.set(envBytes, 3);
  view.setBigUint64(3 + envBytes.length, BigInt(terminal), false);
  frame.set(payload, 3 + envBytes.length + 8);
  return frame;
}

function runnerTerminalFrame(runner: number, env: string, terminal: number, payload: number[]): Uint8Array {
  const inner = terminalFrame(env, terminal, payload);
  const frame = new Uint8Array(1 + 8 + inner.length - 1);
  frame[0] = RUNNER_TERMINAL_FRAME;
  new DataView(frame.buffer).setBigUint64(1, BigInt(runner), false);
  frame.set(inner.subarray(1), 9);
  return frame;
}

class FakeSocket implements SocketLike {
  binaryType = "blob";
  sent: Message[] = [];
  onopen: (() => void) | null = null;
  onmessage: ((event: { data: ArrayBuffer | Uint8Array }) => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: (() => void) | null = null;

  send(data: Uint8Array): void {
    const frame = decodeFrame(data);
    if (frame?.kind === "message") this.sent.push(frame.message);
  }

  close(): void {
    this.onclose?.();
  }

  deliver(message: Message): void {
    this.onmessage?.({ data: encodeMessage(message) });
  }

  welcome(run: number, firstRequest = 1 << 32): void {
    this.deliver({ type: "welcome", protocol: 1, build: "test", run, permissions: ["read", "drive"], first_request: firstRequest });
  }
}

function harness() {
  const sockets: FakeSocket[] = [];
  const scheduled: Array<() => void> = [];
  const client = new RuntimeClient({
    url: "ws://test/runtime",
    build: "web-test",
    socket: () => {
      const socket = new FakeSocket();
      sockets.push(socket);
      return socket;
    },
    schedule: (run) => scheduled.push(run),
  });
  return { client, sockets, scheduled };
}

describe("frames", () => {
  it("round-trips a message and reads a terminal frame", () => {
    const hello: Message = { type: "hello", protocol: 1, build: "x" };
    const frame = decodeFrame(encodeMessage(hello));
    expect(frame).toEqual({ kind: "message", message: hello });
    const terminal = terminalFrame("main", 9, [104, 105]);
    expect(decodeFrame(terminal)).toEqual({
      kind: "terminal",
      terminal: { terminal: { environment: "main", terminal: 9 }, bytes: new Uint8Array([104, 105]) },
    });
  });
});

describe("RuntimeClient", () => {
  it("greets, subscribes from scratch and resumes from the last seq after a reconnect", () => {
    const { client, sockets, scheduled } = harness();
    client.connect();
    const first = sockets[0]!;
    first.onopen?.();
    expect(first.sent[0]).toMatchObject({ type: "hello", protocol: 1, revision: PROTOCOL_REVISION });
    first.welcome(7);
    expect(first.sent[1]).toEqual({ type: "subscribe" });
    first.deliver({ type: "feed", feed: "event", seq: 41, kind: { type: "pong", request: 1 } });
    first.close();
    expect(scheduled).toHaveLength(1);
    scheduled[0]!();
    const second = sockets[1]!;
    second.onopen?.();
    second.welcome(7);
    expect(second.sent[1]).toEqual({ type: "subscribe", since: 41 });
  });

  it("starts from a snapshot again when the runtime restarted", () => {
    const { client, sockets, scheduled } = harness();
    client.connect();
    sockets[0]!.onopen?.();
    sockets[0]!.welcome(7);
    sockets[0]!.deliver({ type: "feed", feed: "event", seq: 3, kind: { type: "pong", request: 1 } });
    sockets[0]!.close();
    scheduled[0]!();
    sockets[1]!.onopen?.();
    sockets[1]!.welcome(8);
    expect(sockets[1]!.sent[1]).toEqual({ type: "subscribe" });
  });

  it("numbers commands from the welcome and resolves a direct answered message", async () => {
    const { client, sockets } = harness();
    client.connect();
    const socket = sockets[0]!;
    socket.onopen?.();
    socket.welcome(1, 500);
    const asked = client.ask({ area: "runtime", verb: "describe" });
    const sent = socket.sent.at(-1);
    expect(sent).toMatchObject({ type: "command", id: 500 });
    socket.deliver({ type: "reply", id: 500, reply: { outcome: "accepted" } });
    socket.deliver({ type: "answered", id: 500, answer: { kind: "done" } });
    await expect(asked).resolves.toEqual({ kind: "done" });
  });

  it("isolates terminal watches by environment even when terminal ids match and sends unwatch", async () => {
    const { client, sockets } = harness();
    client.connect();
    const socket = sockets[0]!;
    socket.onopen?.();
    socket.welcome(1, 10);
    const aBytes: Uint8Array[] = [];
    const bBytes: Uint8Array[] = [];
    const wA = client.watchTerminal({ environment: "A", terminal: 1 }, (chunk) => aBytes.push(chunk));
    socket.deliver({ type: "reply", id: 10, reply: { outcome: "accepted" } });
    await wA;
    const wB = client.watchTerminal({ environment: "B", terminal: 1 }, (chunk) => bBytes.push(chunk));
    socket.deliver({ type: "reply", id: 11, reply: { outcome: "accepted" } });
    await wB;
    socket.onmessage?.({ data: terminalFrame("A", 1, [65]) });
    socket.onmessage?.({ data: terminalFrame("B", 1, [66]) });
    expect(aBytes).toEqual([new Uint8Array([65])]);
    expect(bBytes).toEqual([new Uint8Array([66])]);
    client.unwatchTerminal({ environment: "A", terminal: 1 });
    expect(socket.sent.at(-1)).toMatchObject({
      type: "command",
      command: { area: "terminal", verb: "unwatch", terminal: { environment: "A", terminal: 1 } },
    });
  });

  it("rejects pending ask promises when the connection closes", async () => {
    const { client, sockets } = harness();
    client.connect();
    const socket = sockets[0]!;
    socket.onopen?.();
    socket.welcome(1, 10);
    const asked = client.ask({ area: "runtime", verb: "describe" });
    socket.deliver({ type: "reply", id: 10, reply: { outcome: "accepted" } });
    socket.close();
    await expect(asked).rejects.toThrow("the runtime connection closed");
  });

  it("rejects a refused command with its code", async () => {
    const { client, sockets } = harness();
    client.connect();
    sockets[0]!.onopen?.();
    sockets[0]!.welcome(1, 10);
    const asked = client.ask({ area: "runtime", verb: "describe" });
    sockets[0]!.deliver({ type: "reply", id: 10, reply: { outcome: "refused", code: "not_found", message: "no buffer" } });
    await expect(asked).rejects.toMatchObject({ code: "not_found" });
  });

  it("stops retrying when the runtime refuses the hello", () => {
    const { client, sockets, scheduled } = harness();
    const statuses: string[] = [];
    client.onStatus((status) => statuses.push(status.status));
    client.connect();
    sockets[0]!.onopen?.();
    sockets[0]!.deliver({ type: "refused", code: "forbidden", message: "not paired" });
    sockets[0]!.close();
    expect(statuses).toContain("refused");
    expect(scheduled).toHaveLength(0);
  });

  it("announces the revision of the protocol it is built with", () => {
    expect(PROTOCOL_REVISION).toBe(runtimeProtocol.revision);
  });

  it("stops as incompatible on another major version or a newer minimum revision", () => {
    const welcome = { type: "welcome" as const, build: "test", run: 1 };
    expect(incompatibility({ ...welcome, protocol: 1 })).toBeUndefined();
    expect(incompatibility({ ...welcome, protocol: 1, revision: 9, min_revision: PROTOCOL_REVISION })).toBeUndefined();
    expect(incompatibility({ ...welcome, protocol: 2 })).toBeDefined();
    expect(incompatibility({ ...welcome, protocol: 1, min_revision: PROTOCOL_REVISION + 1 })).toBeDefined();

    const { client, sockets, scheduled } = harness();
    const statuses: string[] = [];
    client.onStatus((status) => statuses.push(status.status));
    client.connect();
    sockets[0]!.onopen?.();
    sockets[0]!.deliver({ ...welcome, protocol: 2 });
    expect(statuses).toContain("incompatible");
    expect(sockets[0]!.sent).toHaveLength(1);
    sockets[0]!.close();
    expect(scheduled).toHaveLength(0);
  });

  it("reads a refused hello of another version as incompatible, not as a pairing", () => {
    const { client, sockets } = harness();
    const statuses: string[] = [];
    client.onStatus((status) => statuses.push(status.status));
    client.connect();
    sockets[0]!.onopen?.();
    sockets[0]!.deliver({ type: "refused", code: "unsupported", message: "another major version" });
    expect(statuses).toContain("incompatible");
    expect(statuses).not.toContain("refused");
  });
});

describe("relayed runners", () => {
  it("greets the runner through the parent, follows it and gets its terminal bytes", async () => {
    const { client, sockets, scheduled } = harness();
    client.connect();
    const socket = sockets[0]!;
    socket.onopen?.();
    socket.welcome(1, 100);
    const runner = client.relay(4);
    runner.connect();
    expect(socket.sent.at(-1)).toMatchObject({ type: "via_runner", runner: 4, message: { type: "hello" } });
    socket.deliver({
      type: "via_runner",
      runner: 4,
      message: { type: "welcome", protocol: 1, build: "runner", run: 3, permissions: ["read"], first_request: 900 },
    });
    expect(socket.sent.at(-1)).toEqual({ type: "via_runner", runner: 4, message: { type: "subscribe" } });
    const bytes: Uint8Array[] = [];
    const watching = runner.watchTerminal({ environment: "runner", terminal: 7 }, (chunk) => bytes.push(chunk));
    expect(socket.sent.at(-1)).toMatchObject({ type: "via_runner", runner: 4, message: { type: "command", id: 900 } });
    socket.deliver({ type: "via_runner", runner: 4, message: { type: "reply", id: 900, reply: { outcome: "accepted" } } });
    await expect(watching).resolves.toEqual({ outcome: "accepted" });
    socket.onmessage?.({ data: runnerTerminalFrame(4, "runner", 7, [111, 107]) });
    expect(bytes).toEqual([new Uint8Array([111, 107])]);
    socket.close();
    scheduled[0]!();
    const again = sockets[1]!;
    again.onopen?.();
    again.welcome(1, 200);
    expect(again.sent.at(-1)).toMatchObject({ type: "via_runner", runner: 4, message: { type: "hello" } });
  });
});
