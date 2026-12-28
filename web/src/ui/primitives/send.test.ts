import { beforeEach, describe, expect, it } from "vitest";
import type { Command } from "../../protocol/Command";
import type { Reply } from "../../protocol/Reply";
import { closeSessionCommands } from "../../state/commands/sessions";
import { RuntimeClient, type SocketLike } from "../../runtime/client";
import { AppStore, LOCAL } from "../../state/store";
import { toasts } from "../../state/toasts";
import { sendCommand, sendCommands } from "./send";

function makeStore(sendImpl: (command: Command) => Promise<Reply>): AppStore {
  const socket: SocketLike = {
    binaryType: "arraybuffer",
    send: () => {},
    close: () => {},
    onopen: null,
    onmessage: null,
    onclose: null,
    onerror: null,
  };
  const client = new RuntimeClient({ url: "ws://localhost/runtime", build: "test", socket: () => socket });
  client.send = sendImpl;
  return new AppStore(client);
}

const SAMPLE: Command = { area: "attention", verb: "clear_history" };

describe("sendCommand and sendCommands", () => {
  beforeEach(() => toasts.clear());

  it("shows a toast on refusal and resolves false", async () => {
    const store = makeStore(async () => ({ outcome: "refused", code: "forbidden", message: "not allowed" }));
    const ok = await sendCommand(store, LOCAL, SAMPLE);
    expect(ok).toBe(false);
    expect(toasts.snapshot().shown).toHaveLength(1);
    expect(toasts.snapshot().shown[0]).toMatchObject({ text: "not allowed", level: "error" });
  });

  it("aborts sequential sendCommands on the first refusal without dispatching later commands", async () => {
    const seen: Command[] = [];
    const store = makeStore(async (command) => {
      seen.push(command);
      if (seen.length === 1) return { outcome: "accepted" };
      if (seen.length === 2) return { outcome: "refused", code: "busy", message: "try later" };
      return { outcome: "accepted" };
    });

    const ok = await sendCommands(store, LOCAL, [SAMPLE, SAMPLE, SAMPLE]);
    expect(ok).toBe(false);
    expect(seen).toHaveLength(2);
    expect(toasts.snapshot().shown.map((toast) => toast.text)).toEqual(["try later"]);
  });
});

describe("closing a session", () => {
  beforeEach(() => toasts.clear());

  const missingTerminals = (seen: string[]) =>
    makeStore(async (command) => {
      seen.push(command.area);
      return command.area === "terminal"
        ? { outcome: "refused", code: "not_found", message: "this runtime runs no terminal of that name" }
        : { outcome: "accepted" };
    });

  it("closes one with only a chat without naming a terminal", async () => {
    const seen: string[] = [];
    const commands = closeSessionCommands("main", 1, [{ id: 1, kind: "Chat" }]);
    expect(await sendCommands(missingTerminals(seen), LOCAL, commands)).toBe(true);
    expect(seen).toEqual(["chat", "node", "session"]);
    expect(toasts.snapshot().shown).toEqual([]);
  });

  it("goes on when a terminal is already gone", async () => {
    const seen: string[] = [];
    const commands = closeSessionCommands("main", 1, [{ id: 1, kind: "Terminal" }]);
    expect(await sendCommands(missingTerminals(seen), LOCAL, commands)).toBe(true);
    expect(seen).toEqual(["terminal", "node", "session"]);
    expect(toasts.snapshot().shown).toEqual([]);
  });
});
