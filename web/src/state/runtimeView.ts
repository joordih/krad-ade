import type { AgentRef } from "../protocol/AgentRef";
import type { ChatMessage } from "../protocol/ChatMessage";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { EnvironmentHost } from "../protocol/EnvironmentHost";
import type { Event } from "../protocol/Event";
import type { Feed } from "../protocol/Feed";
import type { KraddieState } from "../protocol/KraddieState";
import type { Snapshot } from "../protocol/Snapshot";
import type { TerminalSummary } from "../protocol/TerminalSummary";
import {
  attentionCleared,
  attentionFromSnapshot,
  attentionLeft,
  attentionRaised,
  EMPTY_ATTENTION,
  type Attention,
} from "./attention";
import {
  appendToMessage,
  chatsFromSummaries,
  cutMessages,
  setMessage,
  withAsk,
  withChat,
  withEarlier,
  withoutAsk,
  withoutChat,
  type Chats,
  type ChatView,
} from "./chats";
import { applyChange, ordered, withEnvironment } from "./environments";
import { applyFolderChanged, withFileDiagnostics, withListing, type FileDiagnosticMap, type FolderListings } from "./files";
import { sameHost, withGitRead } from "./git";
import { kraddieKey } from "./kraddies";
import {
  EMPTY_PROMPTS,
  promptEnded,
  promptRaised,
  promptsFromSnapshot,
  signInAsked,
  signInSettled,
  type Prompts,
} from "./prompts";

export type { ChatKey, ChatView } from "./chats";
export { chatKey } from "./chats";

export type RuntimeView = {
  snapshot: Snapshot | undefined;
  seq: number | undefined;
  environments: EnvironmentData[];
  chats: Chats;
  attention: Attention;
  folders: FolderListings;
  diagnostics: FileDiagnosticMap;
  prompts: Prompts;
};

export const EMPTY_VIEW: RuntimeView = {
  snapshot: undefined,
  seq: undefined,
  environments: [],
  chats: {},
  attention: EMPTY_ATTENTION,
  folders: {},
  diagnostics: {},
  prompts: EMPTY_PROMPTS,
};

export function fromSnapshot(snapshot: Snapshot): RuntimeView {
  return {
    ...EMPTY_VIEW,
    snapshot,
    seq: snapshot.seq,
    environments: snapshot.environments,
    chats: chatsFromSummaries(snapshot.chats),
    attention: attentionFromSnapshot(snapshot.attention),
    prompts: promptsFromSnapshot(snapshot),
  };
}

function withKraddies(view: RuntimeView, change: (known: KraddieState[]) => KraddieState[]): RuntimeView {
  if (!view.snapshot) return view;
  const kraddies = view.snapshot.kraddies;
  return { ...view, snapshot: { ...view.snapshot, kraddies: { ...kraddies, kraddies: change(kraddies.kraddies) } } };
}

const MAX_PROBLEMS = 16;

function assertNever(value: never): never {
  throw new Error(`unhandled event: ${JSON.stringify(value)}`);
}

function withSnapshot(view: RuntimeView, update: (snapshot: Snapshot) => Snapshot): RuntimeView {
  return view.snapshot ? { ...view, snapshot: update(view.snapshot) } : view;
}

function sameRef(left: AgentRef, right: AgentRef): boolean {
  return left.environment === right.environment && left.terminal === right.terminal;
}

function upsertBy<T>(items: readonly T[], item: T, same: (known: T) => boolean): T[] {
  return [...items.filter((known) => !same(known)), item];
}

function upsertEnvHost(
  hosts: readonly EnvironmentHost[],
  environment: string,
  update: (known: EnvironmentHost) => EnvironmentHost,
): EnvironmentHost[] {
  const existing = hosts.find((entry) => entry.environment === environment) ?? {
    environment,
    state: { state: "disconnected" },
    bus: { bus: "absent" },
    agents: [],
  };
  return upsertBy(hosts, update(existing), (entry) => entry.environment === environment);
}

function withTerminalSummary(
  terminals: readonly TerminalSummary[],
  terminal: AgentRef,
  update: (known: TerminalSummary) => TerminalSummary,
): TerminalSummary[] {
  const existing = terminals.find((entry) => sameRef(entry.terminal, terminal)) ?? {
    terminal,
    run: { run: "running" },
    program: [],
  };
  return upsertBy(terminals, update(existing), (entry) => sameRef(entry.terminal, terminal));
}

function changeChat(view: RuntimeView, chat: AgentRef, change: (known: ChatView) => ChatView): RuntimeView {
  return { ...view, chats: withChat(view.chats, chat, change) };
}

export function applyEvent(view: RuntimeView, event: Event): RuntimeView {
  const kind = event.kind;
  switch (kind.type) {
    case "environment_opened":
      return { ...view, environments: withEnvironment(view.environments, kind.environment) };
    case "environment_closed":
      return { ...view, environments: view.environments.filter((known) => known.name !== kind.environment) };
    case "environments_ordered":
      return { ...view, environments: ordered(view.environments, kind.order) };
    case "environment_changed":
      return {
        ...view,
        environments: view.environments.map((known) =>
          known.name === kind.environment ? kind.changes.reduce(applyChange, known) : known,
        ),
      };
    case "settings_changed":
      return withSnapshot(view, (snapshot) => ({ ...snapshot, settings: kind.settings }));
    case "gateway_changed":
      return withSnapshot(view, (snapshot) => ({ ...snapshot, gateway: kind.state }));
    case "models_listed":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        models: {
          listed: upsertBy(
            snapshot.models.listed,
            kind.listed,
            (entry) => entry.harness === kind.listed.harness && sameHost(entry.host, kind.listed.host),
          ),
        },
      }));
    case "harness_checked":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        health: {
          checks: upsertBy(
            snapshot.health.checks,
            { place: kind.place, harness: kind.harness, check: kind.check },
            (entry) => entry.harness === kind.harness && JSON.stringify(entry.place) === JSON.stringify(kind.place),
          ),
        },
      }));
    case "usage_shown":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        usage: {
          shown: upsertBy(
            snapshot.usage.shown,
            { host: kind.host, harness: kind.harness, reading: kind.reading, note: kind.note },
            (entry) => entry.harness === kind.harness && sameHost(entry.host, kind.host),
          ),
        },
      }));
    case "opencode_server":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        opencode: {
          servers: upsertBy(
            snapshot.opencode.servers,
            { host: kind.host, status: kind.status },
            (entry) => sameHost(entry.host, kind.host),
          ),
        },
      }));
    case "host_agents_found":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        hosts: {
          ...snapshot.hosts,
          hosts: upsertEnvHost(snapshot.hosts.hosts, kind.environment, (entry) => ({ ...entry, agents: kind.agents })),
        },
      }));
    case "host_changed":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        hosts: {
          ...snapshot.hosts,
          hosts: upsertEnvHost(snapshot.hosts.hosts, kind.environment, (entry) => ({ ...entry, state: kind.state })),
        },
      }));
    case "remote_bus_changed":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        hosts: {
          ...snapshot.hosts,
          hosts: upsertEnvHost(snapshot.hosts.hosts, kind.environment, (entry) => ({ ...entry, bus: kind.bus })),
        },
      }));
    case "local_agents_found":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        hosts: {
          ...snapshot.hosts,
          local: upsertBy(
            snapshot.hosts.local,
            { place: kind.place, agents: kind.agents },
            (entry) => JSON.stringify(entry.place) === JSON.stringify(kind.place),
          ),
        },
      }));
    case "acp_adapter_changed":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        hosts: {
          ...snapshot.hosts,
          adapters: upsertBy(
            snapshot.hosts.adapters,
            { agent: kind.agent, adapter: kind.adapter },
            (entry) => entry.agent === kind.agent,
          ),
        },
      }));
    case "runner_changed":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        runners: {
          ...snapshot.runners,
          shown: upsertBy(
            snapshot.runners.shown,
            { runner: kind.runner, state: kind.state },
            (entry) => entry.runner === kind.runner,
          ),
        },
      }));
    case "runner_removed":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        runners: {
          shown: snapshot.runners.shown.filter((entry) => entry.runner !== kind.runner),
          buses: snapshot.runners.buses.filter((entry) => entry.runner !== kind.runner),
          logins: snapshot.runners.logins.filter((entry) => entry.runner !== kind.runner),
        },
      }));
    case "runner_bus_changed":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        runners: {
          ...snapshot.runners,
          buses: upsertBy(
            snapshot.runners.buses,
            { runner: kind.runner, bus: kind.bus },
            (entry) => entry.runner === kind.runner,
          ),
        },
      }));
    case "runner_logins_changed":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        runners: {
          ...snapshot.runners,
          logins: upsertBy(
            snapshot.runners.logins,
            { runner: kind.runner, logins: kind.logins, claude_token: kind.claude_token },
            (entry) => entry.runner === kind.runner,
          ),
        },
      }));
    case "agent_status":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        bus: {
          ...snapshot.bus,
          statuses: upsertBy(
            snapshot.bus.statuses,
            { agent: kind.agent, status: kind.status },
            (entry) => sameRef(entry.agent, kind.agent),
          ),
        },
      }));
    case "ask_pending": {
      const { type: _type, ...ask } = kind;
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        bus: {
          ...snapshot.bus,
          asks: upsertBy(snapshot.bus.asks, ask, (entry) => entry.ask === ask.ask),
        },
      }));
    }
    case "ask_settled":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        bus: {
          ...snapshot.bus,
          asks: snapshot.bus.asks.filter((entry) => entry.ask !== kind.ask),
        },
      }));
    case "terminal_ended":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        terminals: withTerminalSummary(snapshot.terminals, kind.terminal, () => ({
          terminal: kind.terminal,
          run: kind.run,
          program: kind.program,
        })),
      }));
    case "terminal_program_status":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        terminals: withTerminalSummary(snapshot.terminals, kind.terminal, (entry) => ({
          ...entry,
          program: kind.records,
        })),
      }));
    case "problem": {
      const { type: _type, ...problem } = kind;
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        problems: [...(snapshot.problems ?? []), problem].slice(-MAX_PROBLEMS),
      }));
    }
    case "digests_changed":
      return withSnapshot(view, (snapshot) => ({
        ...snapshot,
        kraddies: {
          ...snapshot.kraddies,
          digests: upsertBy(
            snapshot.kraddies.digests,
            { owner: kind.owner, book: kind.book },
            (entry) => JSON.stringify(entry.owner) === JSON.stringify(kind.owner),
          ),
        },
      }));
    case "attention_raised":
      return { ...view, attention: attentionRaised(view.attention, kind) };
    case "attention_left":
      return { ...view, attention: attentionLeft(view.attention, kind.target) };
    case "attention_history_cleared":
      return { ...view, attention: attentionCleared(view.attention) };
    case "prompt_raised": {
      const { type: _type, ...pending } = kind;
      return { ...view, prompts: promptRaised(view.prompts, pending) };
    }
    case "prompt_ended":
      return { ...view, prompts: promptEnded(view.prompts, kind.prompt) };
    case "host_prompted": {
      const { type: _type, ...asked } = kind;
      return { ...view, prompts: signInAsked(view.prompts, asked) };
    }
    case "host_prompt_settled":
      return { ...view, prompts: signInSettled(view.prompts, kind.prompt) };
    case "git_read": {
      const { type: _type, ...read } = kind;
      return withSnapshot(view, (snapshot) => ({ ...snapshot, git: withGitRead(snapshot.git, read) }));
    }
    case "folder_changed":
      return { ...view, folders: applyFolderChanged(view.folders, kind) };
    case "diagnostics":
      return { ...view, diagnostics: withFileDiagnostics(view.diagnostics, kind) };
    case "kraddie_changed":
      return withKraddies(view, (known) => [
        ...known.filter((state) => kraddieKey(state) !== kraddieKey(kind.kraddie)),
        kind.kraddie,
      ]);
    case "kraddie_removed":
      return withKraddies(view, (known) => known.filter((state) => kraddieKey(state) !== kind.kraddie));
    case "chat_opened":
    case "chat_state":
      return changeChat(view, kind.chat, (chat) => ({ ...chat, state: kind.state }));
    case "chat_message_added":
    case "chat_message_changed":
      return changeChat(view, kind.chat, (chat) => setMessage(chat, kind.index, kind.message));
    case "chat_message_appended":
      return changeChat(view, kind.chat, (chat) => appendToMessage(chat, kind.index, kind.text));
    case "chat_messages_cut":
      return changeChat(view, kind.chat, (chat) => cutMessages(chat, kind.len));
    case "chat_messages_prepended":
      return changeChat(view, kind.chat, (chat) => ({ ...chat, from: chat.from + kind.count }));
    case "chat_ask": {
      const { type: _type, ...ask } = kind;
      return changeChat(view, ask.chat, (chat) => withAsk(chat, ask));
    }
    case "chat_ask_settled":
      return changeChat(view, kind.chat, (chat) => withoutAsk(chat, kind.ask));
    case "chat_closed":
      return { ...view, chats: withoutChat(view.chats, kind.chat) };
    case "pong":
    case "agent_hooked":
    case "app_event":
    case "webhook_tested":
    case "acp_offers":
    case "opencode_terminal_state":
    case "model_list_failed":
    case "gateway_key_forgotten":
    case "settings_not_saved":
    case "spending_crossed":
    case "terminal_changed":
    case "terminal_launched":
    case "terminal_classified":
    case "agent_state_changed":
    case "perform_requested":
    case "sign_in_wanted":
    case "machine_channel_wanted":
    case "chat_checkpointed":
    case "chat_spent":
    case "chat_image_attached":
    case "upload_progress":
    case "git_finished":
    case "session_changes_read":
    case "worktree_swept":
    case "kraddie_run_failed":
    case "kraddie_not_saved":
    case "review_answered":
    case "code_host_login":
    case "runner_returned":
    case "runner_news":
    case "cloud_patch_offered":
    case "cloud_news":
    case "cloud_session_opened":
      return view;
    default:
      return assertNever(kind);
  }
}

export function prependPage(view: RuntimeView, chat: AgentRef, from: number, messages: ChatMessage[]): RuntimeView {
  return changeChat(view, chat, (known) => withEarlier(known, from, messages));
}

export function withFolderListing(view: RuntimeView, environment: string, dir: string, entries: RuntimeView["folders"][string]): RuntimeView {
  return { ...view, folders: withListing(view.folders, environment, dir, entries) };
}

export function applyFeed(view: RuntimeView, feed: Feed): RuntimeView {
  if (feed.feed === "snapshot") {
    const { feed: _feed, ...snapshot } = feed;
    return fromSnapshot(snapshot);
  }
  const { feed: _feed, ...event } = feed;
  if (view.seq !== undefined && event.seq <= view.seq) return view;
  return { ...applyEvent(view, event), seq: event.seq };
}
