import { describe, expect, it } from "vitest";
import type { AgentRef } from "../protocol/AgentRef";
import type { Feed } from "../protocol/Feed";
import type { RunnerState } from "../protocol/RunnerState";
import { RuntimeClient } from "../runtime/client";
import { draftImages, draftKey, drafts, type DraftKey } from "./drafts";
import { AppStore, LOCAL, runnerKey } from "./store";

const RUNNER = 3;

class FakeClient extends RuntimeClient {
  readonly relayed = new Map<number, FakeClient>();
  readonly fakeFeeds: ((feed: Feed) => void)[] = [];

  constructor() {
    super({ url: "ws://localhost/runtime", build: "test", socket: () => { throw new Error("no socket"); } });
  }

  override onFeed(listener: (feed: Feed) => void): () => void {
    this.fakeFeeds.push(listener);
    return () => undefined;
  }

  override connect(): void {}

  override close(): void {}

  override relay(runner: number): RuntimeClient {
    const client = new FakeClient();
    this.relayed.set(runner, client);
    return client;
  }

  feed(feed: unknown): void {
    for (const listener of this.fakeFeeds) listener(feed as Feed);
  }
}

function snapshot(seq: number, nodes: AgentRef[], open: AgentRef[], runner?: RunnerState["state"]) {
  return {
    feed: "snapshot",
    seq,
    environments: [{ name: "main", nodes: nodes.map(({ terminal }) => ({ id: terminal })), groups: [] }],
    chats: open.map((chat) => ({ tail: { chat, from: 0, messages: [] }, asks: [], state: {} })),
    bus: { asks: [], statuses: [] },
    attention: { waiting: [], history: [] },
    usage: { shown: [] },
    health: { checks: [] },
    runners: { shown: runner ? [{ runner: RUNNER, state: { state: runner } }] : [], buses: [], logins: [] },
  };
}

function attach(client: FakeClient, chat: AgentRef, seq: number) {
  const image = { path: `/r/${chat.terminal}.png`, format: "png" as const };
  client.feed({ feed: "event", seq, kind: { type: "chat_image_attached", chat, image } });
  return image;
}

function shownImages(store: AppStore, runtime: string, chat: AgentRef) {
  const known = store.view(runtime).chats[`${chat.environment}/${chat.terminal}`];
  const key: DraftKey = draftKey(runtime, chat);
  return draftImages(drafts.of(key), known?.attached ?? []);
}

describe("unsent attachments", () => {
  it("stay with their chat after a new snapshot, even while the chat is not open yet", () => {
    const client = new FakeClient();
    const store = new AppStore(client);
    const [open, later, gone] = [11, 12, 13].map((terminal) => ({ environment: "main", terminal })) as [AgentRef, AgentRef, AgentRef];
    client.feed(snapshot(1, [open, later, gone], [open, later, gone]));
    const images = [open, later, gone].map((chat, at) => attach(client, chat, at + 2));
    client.feed(snapshot(9, [open, later], [open]));
    expect(shownImages(store, LOCAL, open)).toEqual([images[0]]);
    expect(shownImages(store, LOCAL, later)).toEqual([images[1]]);
    expect(shownImages(store, LOCAL, gone)).toEqual([]);
  });

  it("do not come back once sent or removed", async () => {
    const client = new FakeClient();
    const store = new AppStore(client);
    const chats = [21, 22].map((terminal) => ({ environment: "main", terminal })) as [AgentRef, AgentRef];
    client.feed(snapshot(1, chats, chats));
    const sent = attach(client, chats[0], 2);
    const removed = attach(client, chats[1], 3);
    await drafts.send(draftKey(LOCAL, chats[0]), [sent], async () => true);
    drafts.change(draftKey(LOCAL, chats[1]), () => ({ removed: [removed.path] }));
    client.feed(snapshot(9, chats, chats));
    for (const chat of chats) expect(shownImages(store, LOCAL, chat)).toEqual([]);
  });

  it("survive a runner that goes away and comes back", () => {
    const client = new FakeClient();
    const store = new AppStore(client);
    const chat = { environment: "main", terminal: 31 };
    client.feed(snapshot(1, [], [], "ready"));
    const first = client.relayed.get(RUNNER)!;
    first.feed(snapshot(1, [chat], [chat]));
    const image = attach(first, chat, 2);
    client.feed(snapshot(2, [], [], "connecting"));
    client.feed(snapshot(3, [], [], "ready"));
    client.relayed.get(RUNNER)!.feed(snapshot(1, [chat], [chat]));
    expect(shownImages(store, runnerKey(RUNNER), chat)).toEqual([image]);
    expect(shownImages(store, LOCAL, chat)).toEqual([]);
  });
});
