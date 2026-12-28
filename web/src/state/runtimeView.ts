import type { AgentPlace } from "../protocol/AgentPlace";
import type { AgentPreset } from "../protocol/AgentPreset";
import type { AgentRef } from "../protocol/AgentRef";
import type { ChatMessage } from "../protocol/ChatMessage";
import type { ChangesRead } from "../protocol/ChangesRead";
import type { CodeHost } from "../protocol/CodeHost";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { EnvironmentHost } from "../protocol/EnvironmentHost";
import type { Event } from "../protocol/Event";
import type { Feed } from "../protocol/Feed";
import type { KraddieState } from "../protocol/KraddieState";
import type { ListedModels } from "../protocol/ListedModels";
import type { LocalAgents } from "../protocol/LocalAgents";
import type { LoginState } from "../protocol/LoginState";
import type { PendingAsk } from "../protocol/PendingAsk";
import type { Snapshot } from "../protocol/Snapshot";
import type { TerminalSummary } from "../protocol/TerminalSummary";
import type { StatusReport } from "../protocol/StatusReport";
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
  attachImage,
  chatKey,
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
import { seedOf, withoutSeed, withSeed, type AcpSeeds } from "./acp";
import { cloudAnswered, cloudOffered, cloudOpened, EMPTY_CLOUD, type CloudState } from "./cloud";
import { withRunnerBus, withRunnerLogins, withRunnerShown, withoutRunnerShown } from "./cloudRunners";
import { sessionChangesKey } from "./changes";
import { applyChange, ordered, withEnvironment } from "./environments";
import { applyFolderChanged, withFileDiagnostics, withListing, type FileDiagnosticMap, type FolderListings } from "./files";
import { sameHost, withGitRead } from "./git";
import { applyHealth, EMPTY_HEALTH, healthFromSnapshot, type Health } from "./health";
import { kraddieKey, memoryOwnerKey } from "./kraddies";
import { applyUsage, EMPTY_USAGE, usageFromSnapshot, type Usage } from "./usage";
import { applyCodeHostLogin, applyReviewAnswer, EMPTY_REVIEW, reviewKey, type ReviewState } from "./review";
import {
  EMPTY_PROMPTS,
  promptEnded,
  promptRaised,
  promptsFromSnapshot,
  signInAsked,
  signInSettled,
  type Prompts,
} from "./prompts";
import { cutTurn, endedTurn, followedTurn, resumedTurns, type Turns } from "./turns";

export type { ChatKey, ChatView } from "./chats";
export { chatKey };

export type RuntimeView = {
  snapshot: Snapshot | undefined;
  seq: number | undefined;
  environments: EnvironmentData[];
  chats: Chats;
  turns: Turns;
  asks: PendingAsk[];
  statuses: StatusReport[];
  attention: Attention;
  usage: Usage;
  health: Health;
  folders: FolderListings;
  diagnostics: FileDiagnosticMap;
  prompts: Prompts;
  acpSeeds: AcpSeeds;
  changes: Record<string, ChangesRead>;
  reviews: Record<string, ReviewState>;
  logins: Partial<Record<CodeHost, LoginState>>;
  cloud: CloudState;
  build: string | undefined;
  finished: number;
};

export const EMPTY_VIEW: RuntimeView = {
  snapshot: undefined,
  seq: undefined,
  environments: [],
  chats: {},
  turns: {},
  asks: [],
  statuses: [],
  attention: EMPTY_ATTENTION,
  usage: EMPTY_USAGE,
  health: EMPTY_HEALTH,
  folders: {},
  diagnostics: {},
  prompts: EMPTY_PROMPTS,
  acpSeeds: {},
  changes: {},
  reviews: {},
  logins: {},
  cloud: EMPTY_CLOUD,
  build: undefined,
  finished: 0,
};

export function fromSnapshot(snapshot: Snapshot): RuntimeView {
  return {
    ...EMPTY_VIEW,
    snapshot,
    seq: snapshot.seq,
    environments: snapshot.environments,
    chats: chatsFromSummaries(snapshot.chats),
    asks: snapshot.bus.asks,
    statuses: snapshot.bus.statuses,
    attention: attentionFromSnapshot(snapshot.attention),
    prompts: promptsFromSnapshot(snapshot),
    usage: usageFromSnapshot(snapshot.usage),
    health: healthFromSnapshot(snapshot.health),
  };
}

function withListedModels(listed: readonly ListedModels[], next: ListedModels): ListedModels[] {
  return [...listed.filter((known) => !(sameHost(known.host, next.host) && known.harness === next.harness)), next];
}

function sameAgentPlace(left: AgentPlace, right: AgentPlace): boolean {
  if (left.place !== right.place) return false;
  return left.place === "native" || (right.place === "wsl" && left.distro === right.distro);
}

function withLocalAgents(local: readonly LocalAgents[], next: LocalAgents): LocalAgents[] {
  return [...local.filter((known) => !sameAgentPlace(known.place, next.place)), next];
}

function withHostAgents(
  hosts: Snapshot["hosts"]["hosts"],
  environment: string,
  agents: AgentPreset[],
): Snapshot["hosts"]["hosts"] {
  const present = hosts.some((known) => known.environment === environment);
  if (present) return hosts.map((known) => (known.environment === environment ? { ...known, agents } : known));
  return [...hosts, { environment, state: { state: "not_shown" }, bus: { bus: "absent" }, agents }];
}

function changeRunners(view: RuntimeView, change: (known: Snapshot["runners"]) => Snapshot["runners"]): RuntimeView {
  if (!view.snapshot) return view;
  return { ...view, snapshot: { ...view.snapshot, runners: change(view.snapshot.runners) } };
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

function withDigests(view: RuntimeView, owner: Snapshot["kraddies"]["digests"][number]["owner"], book: Snapshot["kraddies"]["digests"][number]["book"]): RuntimeView {
  if (!view.snapshot) return view;
  const kraddies = view.snapshot.kraddies;
  const key = memoryOwnerKey(owner);
  const digests = kraddies.digests.filter((known) => memoryOwnerKey(known.owner) !== key);
  return { ...view, snapshot: { ...view.snapshot, kraddies: { ...kraddies, digests: [...digests, { owner, book }] } } };
}

function changeChat(view: RuntimeView, chat: AgentRef, change: (known: ChatView) => ChatView): RuntimeView {
  return { ...view, chats: withChat(view.chats, chat, change) };
}

function followChat(view: RuntimeView, chat: AgentRef, change: (known: ChatView) => ChatView): RuntimeView {
  const next = changeChat(view, chat, change);
  const key = chatKey(chat);
  const shown = next.chats[key];
  return shown ? { ...next, turns: { ...view.turns, [key]: followedTurn(view.turns[key], shown, Date.now()) } } : next;
}

function cutChat(view: RuntimeView, chat: AgentRef, len: number): RuntimeView {
  const key = chatKey(chat);
  const known = view.chats[key];
  const turn = view.turns[key];
  const next = changeChat(view, chat, (shown) => cutMessages(shown, len));
  return known && turn ? { ...next, turns: { ...view.turns, [key]: cutTurn(turn, known, len) } } : next;
}

function closeChat(view: RuntimeView, chat: AgentRef): RuntimeView {
  const key = chatKey(chat);
  const turn = view.turns[key];
  return {
    ...view,
    chats: withoutChat(view.chats, chat),
    turns: turn ? { ...view.turns, [key]: endedTurn(turn, Date.now()) } : view.turns,
  };
}

function askKey(ask: PendingAsk): string {
  return `${ask.agent.environment}/${ask.agent.terminal}/${ask.ask}`;
}

function statusKey(status: StatusReport): string {
  return `${status.agent.environment}/${status.agent.terminal}`;
}

function withPendingAsk(view: RuntimeView, ask: PendingAsk): RuntimeView {
  return { ...view, asks: [...view.asks.filter((known) => askKey(known) !== askKey(ask)), ask] };
}

function withoutPendingAsk(view: RuntimeView, ask: number): RuntimeView {
  return { ...view, asks: view.asks.filter((known) => known.ask !== ask) };
}

function withStatus(view: RuntimeView, status: StatusReport): RuntimeView {
  return { ...view, statuses: [...view.statuses.filter((known) => statusKey(known) !== statusKey(status)), status] };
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
      return view.snapshot ? { ...view, snapshot: { ...view.snapshot, settings: kind.settings } } : view;
    case "models_listed":
      return view.snapshot
        ? {
            ...view,
            snapshot: {
              ...view.snapshot,
              models: { listed: withListedModels(view.snapshot.models.listed, kind.listed) },
            },
          }
        : view;
    case "local_agents_found":
      return view.snapshot
        ? {
            ...view,
            snapshot: {
              ...view.snapshot,
              hosts: {
                ...view.snapshot.hosts,
                local: withLocalAgents(view.snapshot.hosts.local, { place: kind.place, agents: kind.agents }),
              },
            },
          }
        : view;
    case "host_agents_found":
      return view.snapshot
        ? {
            ...view,
            snapshot: {
              ...view.snapshot,
              hosts: {
                ...view.snapshot.hosts,
                hosts: withHostAgents(view.snapshot.hosts.hosts, kind.environment, kind.agents),
              },
            },
          }
        : view;
    case "acp_offers":
      if (kind.listing.listing !== "offered") return view;
      return { ...view, acpSeeds: withSeed(view.acpSeeds, kind.host, kind.agent, seedOf(kind.listing.offered)) };
    case "acp_auth":
      if (kind.auth.listing !== "read" || kind.auth.status?.state !== "unauthenticated") return view;
      return { ...view, acpSeeds: withoutSeed(view.acpSeeds, kind.host, kind.agent) };
    case "gateway_changed":
      return withSnapshot(view, (snapshot) => ({ ...snapshot, gateway: kind.state }));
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
    case "usage_shown": {
      const { type: _type, ...shown } = kind;
      return { ...view, usage: applyUsage(view.usage, shown) };
    }
    case "harness_checked": {
      const { type: _type, ...checked } = kind;
      return { ...view, health: applyHealth(view.health, checked) };
    }
    case "git_read": {
      const { type: _type, ...read } = kind;
      return withSnapshot(view, (snapshot) => ({ ...snapshot, git: withGitRead(snapshot.git, read) }));
    }
    case "folder_changed":
      return { ...view, folders: applyFolderChanged(view.folders, kind) };
    case "diagnostics":
      return { ...view, diagnostics: withFileDiagnostics(view.diagnostics, kind) };
    case "git_finished":
      return { ...view, finished: view.finished + 1 };
    case "session_changes_read":
      return {
        ...view,
        changes: { ...view.changes, [sessionChangesKey(kind.environment, kind.session)]: kind.read },
      };
    case "review_answered": {
      const key = reviewKey(kind.environment, kind.root);
      const known = view.reviews[key] ?? EMPTY_REVIEW;
      return { ...view, reviews: { ...view.reviews, [key]: applyReviewAnswer(known, kind) } };
    }
    case "code_host_login":
      return { ...view, logins: applyCodeHostLogin(view.logins, kind) };
    case "runner_changed":
      return changeRunners(view, (known) => withRunnerShown(known, { runner: kind.runner, state: kind.state }));
    case "runner_removed":
      return changeRunners(view, (known) => withoutRunnerShown(known, kind.runner));
    case "runner_bus_changed":
      return changeRunners(view, (known) => withRunnerBus(known, { runner: kind.runner, bus: kind.bus }));
    case "runner_logins_changed":
      return changeRunners(view, (known) =>
        withRunnerLogins(known, { runner: kind.runner, logins: kind.logins, claude_token: kind.claude_token }),
      );
    case "cloud_patch_offered":
      return { ...view, cloud: cloudOffered(view.cloud, kind.draft) };
    case "cloud_session_opened":
      return { ...view, cloud: cloudOpened(view.cloud, kind) };
    case "kraddie_changed":
      return withKraddies(view, (known) => [
        ...known.filter((state) => kraddieKey(state) !== kraddieKey(kind.kraddie)),
        kind.kraddie,
      ]);
    case "kraddie_removed":
      return withKraddies(view, (known) => known.filter((state) => kraddieKey(state) !== kind.kraddie));
    case "digests_changed":
      return withDigests(view, kind.owner, kind.book);
    case "chat_opened":
    case "chat_state":
      return followChat(view, kind.chat, (chat) => ({ ...chat, state: kind.state }));
    case "chat_message_added":
    case "chat_message_changed":
      return followChat(view, kind.chat, (chat) => setMessage(chat, kind.index, kind.message));
    case "chat_message_appended":
      return changeChat(view, kind.chat, (chat) => appendToMessage(chat, kind.index, kind.text));
    case "chat_messages_cut":
      return cutChat(view, kind.chat, kind.len);
    case "chat_messages_prepended":
      return changeChat(view, kind.chat, (chat) => ({ ...chat, from: chat.from + kind.count }));
    case "chat_ask": {
      const { type: _type, ...ask } = kind;
      return changeChat(view, ask.chat, (chat) => withAsk(chat, ask));
    }
    case "ask_pending": {
      const { type: _type, ...ask } = kind;
      return withPendingAsk(view, ask);
    }
    case "ask_settled":
      return withoutPendingAsk(view, kind.ask);
    case "agent_status": {
      const { type: _type, ...status } = kind;
      return withStatus(view, status);
    }
    case "chat_image_attached":
      return changeChat(view, kind.chat, (chat) => attachImage(chat, kind.image));
    case "chat_ask_settled":
      return changeChat(view, kind.chat, (chat) => withoutAsk(chat, kind.ask));
    case "chat_closed":
      return closeChat(view, kind.chat);
    case "pong":
    case "agent_hooked":
    case "artifact_saved":
    case "app_event":
    case "webhook_tested":
    case "opencode_terminal_state":
    case "antigravity_turn_state":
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
    case "upload_progress":
    case "worktree_swept":
    case "kraddie_run_failed":
    case "kraddie_not_saved":
    case "runner_returned":
    case "runner_news":
    case "cloud_news":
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

export function answeredPatch(view: RuntimeView, draft: number): RuntimeView {
  return { ...view, cloud: cloudAnswered(view.cloud, draft) };
}

export function withBuild(view: RuntimeView, build: string): RuntimeView {
  return { ...view, build };
}

export function applyFeed(view: RuntimeView, feed: Feed): RuntimeView {
  if (feed.feed === "snapshot") {
    const { feed: _feed, ...snapshot } = feed;
    const next = fromSnapshot(snapshot);
    return { ...next, build: view.build, turns: resumedTurns(next.chats, view.turns, Date.now()) };
  }
  const { feed: _feed, ...event } = feed;
  if (view.seq !== undefined && event.seq <= view.seq) return view;
  return { ...applyEvent(view, event), seq: event.seq };
}
