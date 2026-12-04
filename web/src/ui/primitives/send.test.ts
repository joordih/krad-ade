import { describe, expect, it } from "vitest";
import type { Command } from "../../protocol/Command";
import type { Reply } from "../../protocol/Reply";
import { RuntimeClient, type SocketLike } from "../../runtime/client";
import { AppStore, LOCAL } from "../../state/store";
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
  it("records a notice on refusal and resolves false", async () => {
    const store = makeStore(async () => ({ outcome: "refused", code: "forbidden", message: "not allowed" }));
    const ok = await sendCommand(store, LOCAL, SAMPLE);
    expect(ok).toBe(false);
    expect(store.snapshot().notices).toHaveLength(1);
    expect(store.snapshot().notices[0]).toMatchObject({ message: "not allowed", code: "forbidden" });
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
    expect(store.snapshot().notices.map((n) => n.message)).toEqual(["try later"]);
  });
});
