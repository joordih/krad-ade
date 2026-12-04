import { useSyncExternalStore } from "react";
import type { AgentRef } from "../protocol/AgentRef";
import type { Answer } from "../protocol/Answer";
import type { Command } from "../protocol/Command";
import type { Reply } from "../protocol/Reply";
import { RuntimeClient, type ConnectionStatus } from "../runtime/client";
import { reloadTheme } from "../runtime/http";
import { applyFeed, EMPTY_VIEW, prependPage, withFolderListing, type RuntimeView } from "./runtimeView";
import { LOCAL, runnerKey, type RuntimeKey } from "./runtimes";

export { LOCAL, runnerKey, type RuntimeKey } from "./runtimes";

const EARLIER_PAGE = 40;
const MAX_NOTICES = 5;
const NOT_REACHED = "that runtime is not reached";

export type Notice = {
  id: number;
  message: string;
  code?: string;
};

export type AppState = {
  status: ConnectionStatus;
  views: Record<RuntimeKey, RuntimeView>;
  notices: readonly Notice[];
};

type Listener = () => void;

export class AppStore {
  private state: AppState = { status: { status: "connecting" }, views: { [LOCAL]: EMPTY_VIEW }, notices: [] };
  private nextNoticeId = 1;
  private readonly listeners = new Set<Listener>();
  private readonly runners = new Map<RuntimeKey, RuntimeClient>();

  constructor(readonly local: RuntimeClient) {
    local.onStatus((status) => this.set({ ...this.state, status }));
    local.onRefusal(({ code, message }) => this.notify(message, code));
    local.onFeed((feed) => {
      if (feed.feed === "event" && feed.kind.type === "settings_changed") reloadTheme();
      if (feed.feed === "event" && feed.kind.type === "problem") {
        this.notify(feed.kind.message, feed.kind.code);
      }
      this.setView(LOCAL, applyFeed(this.view(LOCAL), feed));
      this.reachRunners();
    });
  }

  notify(message: string, code?: string): void {
    if (!message) return;
    const notice: Notice = code ? { id: this.nextNoticeId++, message, code } : { id: this.nextNoticeId++, message };
    const filtered = this.state.notices.filter((existing) => existing.message !== message || existing.code !== code);
    this.set({ ...this.state, notices: [...filtered, notice].slice(-MAX_NOTICES) });
  }

  dismissNotice(id: number): void {
    const notices = this.state.notices.filter((notice) => notice.id !== id);
    if (notices.length !== this.state.notices.length) {
      this.set({ ...this.state, notices });
    }
  }

  start(): void {
    this.local.connect();
  }

  stop(): void {
    for (const runner of this.runners.values()) runner.close();
    this.local.close();
  }

  subscribe = (listener: Listener): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  snapshot = (): AppState => this.state;

  view(key: RuntimeKey): RuntimeView {
    return this.state.views[key] ?? EMPTY_VIEW;
  }

  client(key: RuntimeKey): RuntimeClient | undefined {
    return key === LOCAL ? this.local : this.runners.get(key);
  }

  send(key: RuntimeKey, command: Command): Promise<Reply> {
    const client = this.client(key);
    return client ? client.send(command) : Promise.reject(new Error(NOT_REACHED));
  }

  ask(key: RuntimeKey, command: Command): Promise<Answer> {
    const client = this.client(key);
    return client ? client.ask(command) : Promise.reject(new Error(NOT_REACHED));
  }

  async loadEarlier(key: RuntimeKey, chat: AgentRef, before: number): Promise<void> {
    if (before <= 0) return;
    const answer = await this.ask(key, {
      area: "chat",
      verb: "page",
      chat,
      before,
      count: Math.min(EARLIER_PAGE, before),
    });
    if (answer.kind !== "chat_page") return;
    this.setView(key, prependPage(this.view(key), chat, answer.from, answer.messages));
  }

  async loadFolder(key: RuntimeKey, environment: string, dir: string): Promise<void> {
    const answer = await this.ask(key, { area: "file", environment, ask: { verb: "list", dir } });
    if (answer.kind !== "entries") return;
    this.setView(key, withFolderListing(this.view(key), environment, dir, answer.entries));
  }

  private set(state: AppState): void {
    this.state = state;
    for (const listener of this.listeners) listener();
  }

  private setView(key: RuntimeKey, view: RuntimeView): void {
    this.set({ ...this.state, views: { ...this.state.views, [key]: view } });
  }

  private reachRunners(): void {
    const shown = this.view(LOCAL).snapshot?.runners.shown ?? [];
    const active = new Set<RuntimeKey>();
    for (const { runner, state } of shown) {
      const key = runnerKey(runner);
      if (state.state !== "ready") continue;
      active.add(key);
      if (this.runners.has(key)) continue;
      const client = this.local.relay(runner);
      this.runners.set(key, client);
      client.onRefusal(({ code, message }) => this.notify(message, code));
      client.onFeed((feed) => {
        if (feed.feed === "event" && feed.kind.type === "problem") {
          this.notify(feed.kind.message, feed.kind.code);
        }
        this.setView(key, applyFeed(this.view(key), feed));
      });
      client.connect();
    }
    for (const [key, client] of this.runners.entries()) {
      if (active.has(key)) continue;
      client.close();
      this.runners.delete(key);
      const { [key]: _removed, ...rest } = this.state.views;
      this.set({ ...this.state, views: rest });
    }
  }
}

export function useApp(store: AppStore): AppState {
  return useSyncExternalStore(store.subscribe, store.snapshot);
}
