import { describe, expect, it, vi } from "vitest";
import type { Command } from "../protocol/Command";
import type { Feed } from "../protocol/Feed";
import type { PairingPermissions } from "../protocol/PairingPermissions";
import type { Reply } from "../protocol/Reply";
import type { ConnectionStatus } from "../runtime/client";
import { TerminalLink, type TerminalClient } from "./terminalLink";

const ACCEPTED: Reply = { outcome: "accepted" };
const MISSING: Reply = { outcome: "refused", code: "not_found", message: "this runtime runs no terminal of that name" };
const REF = { environment: "main", terminal: 1 };
const DRIVES: PairingPermissions = ["read", "drive"];
const READS: PairingPermissions = ["read"];
const SIZE = { cols: 80, rows: 24, cell_width_px: 8, cell_height_px: 16 };

function launched(environment: string, terminal: number): Feed {
  return {
    feed: "event",
    seq: 1,
    kind: { type: "terminal_launched", terminal: { environment, terminal }, harness: null, launched_as: "shell", resume: null },
  } as unknown as Feed;
}

function linked(reply: Reply, permissions = DRIVES) {
  const world = { reply, permissions, sent: [] as string[], size: SIZE };
  const feeds: Array<(feed: Feed) => void> = [];
  const statuses: Array<(status: ConnectionStatus) => void> = [];
  const heard = (verb: string) => {
    world.sent.push(verb);
    return Promise.resolve(world.reply);
  };
  const client: TerminalClient = {
    get permissions() {
      return world.permissions;
    },
    send: (command: Command) => heard("verb" in command ? String(command.verb) : command.area),
    watchTerminal: () => heard("watch"),
    unwatchTerminal: () => void world.sent.push("unwatch"),
    onStatus: (listener) => (statuses.push(listener), () => void statuses.splice(statuses.indexOf(listener), 1)),
    onFeed: (listener) => (feeds.push(listener), () => void feeds.splice(feeds.indexOf(listener), 1)),
  };
  const events = { size: () => world.size, onBytes: vi.fn(), onAvailable: vi.fn(), onRefused: vi.fn(), onError: vi.fn() };
  const link = new TerminalLink(client, REF, events);
  const settle = () => new Promise((resolve) => setTimeout(resolve));
  return { world, events, link, settle, feeds, statuses };
}

describe("a terminal on its runtime", () => {
  it("is sized, then watched, then written to", async () => {
    const { world, events, link, settle } = linked(ACCEPTED);
    link.write([1]);
    await settle();
    link.write([2]);
    await settle();
    expect(world.sent).toEqual(["resize", "watch", "write"]);
    expect(events.onAvailable).toHaveBeenLastCalledWith(true);
  });

  it("is neither watched nor written to when the runtime does not run it", async () => {
    const { world, events, link, settle } = linked(MISSING);
    await settle();
    link.write([1]);
    link.resize(SIZE);
    link.close();
    expect(world.sent).toEqual(["resize"]);
    expect(events.onAvailable).toHaveBeenLastCalledWith(false);
    expect(events.onRefused).not.toHaveBeenCalled();
  });

  it("attaches once its own launch is announced", async () => {
    const { world, events, settle, feeds } = linked(MISSING);
    await settle();
    world.reply = ACCEPTED;
    for (const hear of feeds) hear(launched("other", 1));
    await settle();
    expect(world.sent).toEqual(["resize"]);
    for (const hear of feeds) hear(launched("main", 1));
    await settle();
    expect(world.sent).toEqual(["resize", "resize", "watch"]);
    expect(events.onAvailable).toHaveBeenLastCalledWith(true);
  });

  it("sends no watch after it is left before the runtime answered", async () => {
    const { world, link, settle, feeds, statuses } = linked(ACCEPTED);
    link.close();
    await settle();
    expect(world.sent).toEqual(["resize"]);
    expect([feeds.length, statuses.length]).toEqual([0, 0]);
  });

  it("watches again when the connection returns and catches up with a new size", async () => {
    const { world, settle, statuses } = linked(ACCEPTED);
    await settle();
    for (const tell of statuses) tell({ status: "open" } as ConnectionStatus);
    world.size = { ...SIZE, cols: 120 };
    await settle();
    expect(world.sent).toEqual(["resize", "watch", "resize", "watch", "resize"]);
  });

  it("stops writing once the runtime says it is gone", async () => {
    const { world, events, link, settle } = linked(ACCEPTED);
    await settle();
    world.reply = MISSING;
    link.write([1]);
    await settle();
    link.write([2]);
    expect(world.sent).toEqual(["resize", "watch", "write"]);
    expect(events.onAvailable).toHaveBeenLastCalledWith(false);
  });

  it("is only watched and unwatched by a pairing that may not drive it", async () => {
    const { world, events, link, settle } = linked(ACCEPTED, READS);
    world.size = { ...SIZE, cols: 120 };
    await settle();
    link.resize(SIZE);
    link.write([1]);
    await settle();
    link.close();
    expect(world.sent).toEqual(["watch", "unwatch"]);
    expect(events.onAvailable).toHaveBeenLastCalledWith(true);
    expect(events.onRefused).not.toHaveBeenCalled();
  });

  it("follows the permissions each connection brings", async () => {
    const { world, link, settle, statuses } = linked(ACCEPTED, READS);
    const reconnect = async (permissions: PairingPermissions) => {
      world.sent = [];
      world.permissions = permissions;
      for (const tell of statuses) tell({ status: "open" } as ConnectionStatus);
      await settle();
      link.write([1]);
      link.resize(SIZE);
      await settle();
      return world.sent;
    };
    await settle();
    expect(await reconnect(READS)).toEqual(["watch"]);
    expect(await reconnect(DRIVES)).toEqual(["resize", "watch", "write", "resize"]);
    expect(await reconnect(READS)).toEqual(["watch"]);
  });

  it("is watched by a reading pairing once its launch is announced", async () => {
    const { world, settle, feeds } = linked(MISSING, READS);
    await settle();
    world.reply = ACCEPTED;
    for (const hear of feeds) hear(launched("main", 1));
    await settle();
    expect(world.sent).toEqual(["watch", "watch"]);
  });
});
