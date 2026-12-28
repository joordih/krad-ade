import { useSyncExternalStore } from "react";
import type { AgentRef } from "../protocol/AgentRef";
import type { Answer } from "../protocol/Answer";
import type { Command } from "../protocol/Command";
import type { Feed } from "../protocol/Feed";
import type { Reply } from "../protocol/Reply";
import { RuntimeClient, type ConnectionStatus } from "../runtime/client";
import { reloadTheme } from "../runtime/http";
import type { PatchAnswer } from "../protocol/PatchAnswer";
import { answerCloudPatchCommand } from "./commands/cloud";
import { cloudNewsNotice, runnerNewsNotice, runnerRemovedNotice } from "./cloudNews";
import { runnerName } from "./cloudRunners";
import type { CloudRunnerId } from "../protocol/CloudRunnerId";
import { delegations } from "./delegations";
import { drafts } from "./drafts";
import { hasTerminal } from "./environments";
import { answeredPatch, applyFeed, EMPTY_VIEW, prependPage, withBuild, withFolderListing, type RuntimeView } from "./runtimeView";
import { LOCAL, runnerKey, type RuntimeKey } from "./runtimes";
import { messageOf, problemLevel, pushProblem, pushToast } from "./toasts";
import { appEventNotice } from "./variants";

export { LOCAL, runnerKey, type RuntimeKey } from "./runtimes";

const EARLIER_PAGE = 40;
const NOT_REACHED = "that runtime is not reached";

export type AppState = {
  status: ConnectionStatus;
  views: Record<RuntimeKey, RuntimeView>;
};

type Listener = () => void;

export class AppStore {
  private state: AppState = { status: { status: "connecting" }, views: { [LOCAL]: EMPTY_VIEW } };
  private readonly listeners = new Set<Listener>();
  private readonly runners = new Map<RuntimeKey, RuntimeClient>();

  constructor(readonly local: RuntimeClient) {
    delegations.bind(LOCAL, local);
    local.onStatus((status) => {
      this.set({ ...this.state, status });
      if (status.status === "open") this.setView(LOCAL, withBuild(this.view(LOCAL), status.welcome.build));
    });
    local.onRefusal(({ code, message }) => this.notify(message, code));
    local.onFeed((feed) => {
      this.handleCloudEvent(feed);
      this.handleKraddieEvent(feed);
      if (feed.feed === "event" && feed.kind.type === "settings_changed") reloadTheme();
      if (feed.feed === "event" && feed.kind.type === "problem") pushProblem(feed.kind);
      this.announce(LOCAL, feed);
      this.follow(LOCAL, feed);
      this.reachRunners();
    });
  }

  notify(message: string, code?: string): void {
    pushToast({ level: code ? problemLevel(code) : "error", text: message });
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

  answerPatch(draft: number, answer: PatchAnswer): void {
    this.setView(LOCAL, answeredPatch(this.view(LOCAL), draft));
    this.send(LOCAL, answerCloudPatchCommand(draft, answer)).catch((error: unknown) =>
      pushToast({ level: "error", text: messageOf(error) }),
    );
  }

  private handleKraddieEvent(feed: Feed): void {
    if (feed.feed !== "event") return;
    const kind = feed.kind;
    if (kind.type === "kraddie_not_saved") pushToast({ level: "error", text: kind.error });
    if (kind.type === "kraddie_run_failed") {
      pushToast({ level: "error", text: `${kind.task}: ${kind.reason}` });
    }
  }

  private handleCloudEvent(feed: Feed): void {
    if (feed.feed !== "event") return;
    const nameOf = (runner: CloudRunnerId) => runnerName(this.view(LOCAL).snapshot?.settings, runner);
    const kind = feed.kind;
    if (kind.type === "cloud_news") {
      const notice = cloudNewsNotice(kind, nameOf);
      if (!notice) return;
      pushToast(notice.toast);
      if (notice.open) window.open(notice.open, "_blank", "noopener");
      if (kind.news === "hosted") this.refreshRunner(kind.runner);
      if (kind.news === "preparing") this.refreshRunners();
      return;
    }
    if (kind.type === "runner_news") {
      const notice = runnerNewsNotice(kind, nameOf);
      if (notice) pushToast(notice);
      return;
    }
    if (kind.type === "runner_removed") {
      this.dropRunner(kind.runner);
      pushToast(runnerRemovedNotice(kind));
      return;
    }
    if (kind.type === "cloud_session_opened" || kind.type === "runner_returned") this.refreshRunners();
  }

  private dropRunner(runner: CloudRunnerId): void {
    const key = runnerKey(runner);
    this.runners.get(key)?.close();
    this.runners.delete(key);
    const views = { ...this.state.views };
    delete views[key];
    this.set({ ...this.state, views });
  }

  private refreshRunner(runner: CloudRunnerId): void {
    this.refreshRunnerKey(runnerKey(runner));
  }

  private refreshRunners(): void {
    for (const key of this.runners.keys()) this.refreshRunnerKey(key);
  }

  private refreshRunnerKey(key: RuntimeKey): void {
    const client = this.runners.get(key);
    if (!client) return;
    client
      .snapshot()
      .then((snapshot) => {
        if (snapshot.seq < (this.view(key).seq ?? -1)) return;
        this.follow(key, { feed: "snapshot", ...snapshot });
      })
      .catch(() => undefined);
  }

  private set(state: AppState): void {
    this.state = state;
    for (const listener of this.listeners) listener();
  }

  private setView(key: RuntimeKey, view: RuntimeView): void {
    this.set({ ...this.state, views: { ...this.state.views, [key]: view } });
  }

  private follow(key: RuntimeKey, feed: Feed): void {
    const known = this.view(key);
    const next = applyFeed(known, feed);
    if (feed.feed === "snapshot") {
      drafts.keepAttached(key, Object.values(known.chats).filter(({ chat }) => hasTerminal(next.environments, chat)));
    }
    this.setView(key, next);
  }

  private announce(key: RuntimeKey, feed: Feed): void {
    if (feed.feed !== "event" || feed.kind.type !== "app_event") return;
    const kind = feed.kind;
    const view = this.view(key);
    const runs = view.environments.find((known) => known.name === kind.environment)?.variant_runs?.runs;
    const notice = appEventNotice(kind.event, runs, view.snapshot?.settings ?? {});
    if (notice) pushToast(notice);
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
      delegations.bind(key, client);
      client.onRefusal(({ code, message }) => this.notify(message, code));
      client.onFeed((feed) => {
        this.handleKraddieEvent(feed);
        if (feed.feed === "event" && feed.kind.type === "problem") pushProblem(feed.kind);
        this.announce(key, feed);
        this.follow(key, feed);
      });
      client.onStatus((status) => {
        if (status.status === "open") this.setView(key, withBuild(this.view(key), status.welcome.build));
      });
      client.connect();
    }
    for (const [key, client] of this.runners.entries()) {
      if (active.has(key)) continue;
      client.close();
      this.runners.delete(key);
      drafts.keepAttached(key, Object.values(this.view(key).chats));
      const { [key]: _removed, ...rest } = this.state.views;
      this.set({ ...this.state, views: rest });
    }
  }
}

export function useApp(store: AppStore): AppState {
  return useSyncExternalStore(store.subscribe, store.snapshot);
}
