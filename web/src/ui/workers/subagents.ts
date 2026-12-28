import type { AgentPreset } from "../../protocol/AgentPreset";
import type { AgentRef } from "../../protocol/AgentRef";
import type { AgentState } from "../../protocol/AgentState";
import type { ChatState } from "../../protocol/ChatState";
import type { EnvironmentData } from "../../protocol/EnvironmentData";
import type { Session } from "../../protocol/Session";
import type { Worker } from "../../protocol/Worker";
import { chatKey, type ChatView } from "../../state/chats";
import { environmentNamed } from "../../state/environments";
import { harnessLabel } from "../../state/harnesses";
import type { RuntimeView } from "../../state/runtimeView";
import { sessionOfTerminal } from "../../state/sessions";
import { isLedBy, sessionLedBy, shownActivity, workerItem, workerTitle, type WorkerItem } from "../../state/workers";
import { offerSource } from "../chat/composer/chatModels";
import { modelName } from "../chat/composer/models";

export type SubagentKind = "running" | "waiting" | "done" | "failed";

export type Subagent = {
  chat: AgentRef;
  item: WorkerItem;
  place: string | undefined;
  title: string;
  harness: AgentPreset | undefined;
  setup: string;
  kind: SubagentKind;
  status: string;
  line: string;
  since: number | undefined;
  until: number | undefined;
};

type SubagentSource = Pick<RuntimeView, "snapshot" | "environments" | "chats" | "asks" | "turns">;
type Standing = Pick<Subagent, "kind" | "status">;

const SEPARATOR = " · ";
const SECOND_MS = 1000;
const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const JUST_NOW = "just now";

const CLOSED: Standing = { kind: "done", status: "Closed" };
const STARTING: Standing = { kind: "waiting", status: "Starting" };
const ANSWER_WANTED: Standing = { kind: "waiting", status: "Waiting for an answer" };
const RUNNING: Standing = { kind: "running", status: "Running" };
const IDLE: Standing = { kind: "done", status: "Idle" };
const DONE: Standing = { kind: "done", status: "Done" };
const NODE_STANDING: Record<AgentState, Standing> = {
  Working: RUNNING,
  WaitingForInput: { kind: "waiting", status: "Waiting for input" },
  Idle: IDLE,
  Done: DONE,
};
const COUNTED: readonly (readonly [SubagentKind, string])[] = [
  ["running", "running"],
  ["waiting", "waiting"],
  ["done", "done"],
  ["failed", "failed"],
];

function chatStanding(state: ChatState, asked: boolean, ended: boolean): Standing {
  if (state.problem) return { kind: "failed", status: state.problem };
  if (asked) return ANSWER_WANTED;
  if (state.working) return RUNNING;
  if (!state.alive) return STARTING;
  return ended ? DONE : IDLE;
}

function standingOf(item: WorkerItem, chat: ChatView | undefined, ended: boolean): Standing {
  if (item.worker.session == null) return CLOSED;
  const asked = item.needsYou || (chat?.asks.length ?? 0) > 0;
  if (chat?.state) return chatStanding(chat.state, asked, ended);
  if (asked) return ANSWER_WANTED;
  return item.node ? NODE_STANDING[item.node.state] : STARTING;
}

function subagentOf(source: SubagentSource, environment: EnvironmentData, worker: Worker, place?: string): Subagent {
  const chat: AgentRef = { environment: environment.name, terminal: worker.terminal };
  const item = workerItem(environment, worker, source.asks);
  const shown = source.chats[chatKey(chat)];
  const turn = source.turns[chatKey(chat)];
  const standing = standingOf(item, shown, turn?.until !== undefined);
  const harness = shown?.state?.harness ?? item.node?.harness ?? worker.reopen?.harness;
  const choice = item.node?.choice ?? worker.reopen?.choice;
  const model = shown?.state?.chosen_model ?? shown?.state?.model ?? choice?.model;
  const setup = [
    place,
    harness && harnessLabel(source.snapshot?.settings, harness),
    model && modelName(offerSource(source.snapshot, environment.host), harness, model),
  ];
  return {
    chat,
    item,
    place,
    title: workerTitle(worker.task),
    harness,
    setup: setup.filter(Boolean).join(SEPARATOR),
    ...standing,
    line: standing.kind === "running" ? shownActivity(shown) : (turn?.line ?? ""),
    since: turn?.since,
    until: turn?.until,
  };
}

function awaySubagents(source: SubagentSource, session: Session, lead: number): Subagent[] {
  const led = (session.lead?.away ?? []).filter((away) => isLedBy(session, away, lead));
  return led.flatMap((away) => {
    const environment = environmentNamed(source.environments, away.environment);
    if (!environment) return [];
    const home = sessionOfTerminal(environment, away.terminal);
    const worker: Worker = { terminal: away.terminal, task: away.task, session: home?.id ?? null };
    return [subagentOf(source, environment, worker, away.environment)];
  });
}

export function isActive({ kind }: Pick<Subagent, "kind">): boolean {
  return kind === "running" || kind === "waiting";
}

export function subagentsOf(source: SubagentSource, lead: AgentRef): Subagent[] {
  const environment = environmentNamed(source.environments, lead.environment);
  const session = sessionLedBy(environment, lead.terminal);
  if (!environment || !session) return [];
  const known = [
    ...(session.lead?.workers ?? [])
      .filter((worker) => isLedBy(session, worker, lead.terminal))
      .map((worker) => subagentOf(source, environment, worker)),
    ...awaySubagents(source, session, lead.terminal),
  ].reverse();
  return [...known.filter(isActive), ...known.filter((agent) => !isActive(agent))];
}

export function duration(milliseconds: number): string {
  const seconds = Math.max(0, Math.floor(milliseconds / SECOND_MS));
  if (seconds < MINUTE) return `${seconds}s`;
  if (seconds < HOUR) return `${Math.floor(seconds / MINUTE)}m`;
  if (seconds < DAY) return `${Math.floor(seconds / HOUR)}h`;
  return `${Math.floor(seconds / DAY)}d`;
}

export function subagentTook({ since, until }: Pick<Subagent, "since" | "until">, now: number): string | undefined {
  return since === undefined ? undefined : duration((until ?? now) - since);
}

export function subagentAge({ until }: Pick<Subagent, "until">, now: number): string | undefined {
  if (until === undefined) return undefined;
  return now - until < MINUTE * SECOND_MS ? JUST_NOW : `${duration(now - until)} ago`;
}

export function subagentsSummary(agents: readonly Pick<Subagent, "kind">[]): string {
  const counts = COUNTED.flatMap(([kind, name]) => {
    const count = agents.filter((agent) => agent.kind === kind).length;
    return count > 0 ? [`${count} ${name}`] : [];
  });
  return [...counts, agents.length === 1 ? "1 subagent" : `${agents.length} subagents`].join(SEPARATOR);
}
