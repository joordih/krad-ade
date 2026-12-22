import type { AgentPreset } from "../protocol/AgentPreset";
import type { AgentRef } from "../protocol/AgentRef";
import type { AgentState } from "../protocol/AgentState";
import type { AskAnswer } from "../protocol/AskAnswer";
import type { ChatMessage } from "../protocol/ChatMessage";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { GroupId } from "../protocol/GroupId";
import type { PairingPermission } from "../protocol/PairingPermission";
import type { PendingAsk } from "../protocol/PendingAsk";
import type { Session } from "../protocol/Session";
import type { SessionLead } from "../protocol/SessionLead";
import type { Spend } from "../protocol/Spend";
import type { TerminalGroup } from "../protocol/TerminalGroup";
import type { TerminalNode } from "../protocol/TerminalNode";
import type { ToolCall } from "../protocol/ToolCall";
import type { Worker } from "../protocol/Worker";
import { chatKey, type ChatView } from "./chats";

export const WORKER_LABEL = "Worker";
export const LEAD_LABEL = "Lead";
export const STARTING_LABEL = "Starting…";
export const CLOSED_LABEL = "Finished · open to read or continue it";
export const NEEDS_YOU_LABEL = "needs you";
export const ANSWER_IN_SESSION_LABEL = "Answer in session";
export const MORE_PREFIX = "+";
export const MORE_SUFFIX = " more";
export const STOP_TITLE = "Stop its workers?";
export const STOP_CONFIRM = "Stop workers";
export const STOP_CANCEL = "Cancel";
export const STOP_WARNING =
  "Workers of this lead are still working. They stop and their sessions close; their chats can be reopened later from the lead.";
export const CLOSE_SESSION_WARNING =
  "Workers of this lead are still working. They stop, and this session closes with all its terminals and chats.";
export const ORCHESTRATOR_LABEL = "Orchestrator";
export const DELEGATION_TOGGLE_LABEL = "Answer agent requests here";

const HOST_CLI_PROGRAM = "krad-ade-agents";
const SPAWN_VERB = " spawn ";
const ESCAPE = "\\";
const SUBJECT_SEPARATOR = ": ";
const QUESTION_SEPARATOR = " · ";
const NO_TASK = "No task";
const USD_PREFIX = "$";
const USD_DECIMALS = 2;
const BELOW_A_CENT = "<$0.01";
const TOKEN_SCALE = 1000;
const TOKEN_UNITS = ["", "k", "M", "B"];
const TOKEN_DECIMALS = 1;
const TOKENS_SUFFIX = " tokens";
const SPEND_SEPARATOR = " · ";
const DEFAULT_DENY = "Denied from the workers view.";
const KEEP_PLANNING = "Keep planning";
const WORKING_STATES: ReadonlySet<AgentState> = new Set(["Working", "WaitingForInput"]);

export type WorkerItem = {
  worker: Worker;
  terminal: number;
  task: string;
  open: boolean;
  node: TerminalNode | undefined;
  state: AgentState | undefined;
  shownState: AgentState | undefined;
  needsYou: boolean;
  activity: string;
  ask: PendingAsk | undefined;
  spent: string | null;
  group: GroupId | null;
  session: Session | undefined;
  reopenable: boolean;
};

export type WorkerSpot = { at: number; call: ToolCall; item: WorkerItem };

export type LeadEndingKind = "dismiss" | "close_session" | "close_tab";

export type LeadEnding = {
  title: string;
  warning: string | null;
  working: boolean;
  workers: WorkerItem[];
};

export type WorkerAskChoice = {
  label: string;
  answer: AskAnswer;
  rejecting: boolean;
};

export type DelegationState = {
  canAnswer: boolean;
  pending: number;
};

const TOOL_REQUEST: Record<string, string> = {
  Shell: "Allow running",
  Read: "Allow reading",
  Edit: "Allow edit to",
  Search: "Allow searching",
  Fetch: "Allow request to",
  Subagent: "Allow subagent",
  Checklist: "Allow plan update",
  Plan: "Allow plan update",
};

const ALLOW_LABEL = "Allow once";
const ALLOW_ALWAYS_LABEL = "Always allow";
const DENY_LABEL = "Deny";
const APPROVE_ACCEPT_EDITS_LABEL = "Yes, and accept edits";
const APPROVE_AUTO_LABEL = "Yes, and use auto mode";
const APPROVE_MANUAL_LABEL = "Yes, approve edits by hand";
const KEEP_PLANNING_LABEL = "No, keep planning";

export function leadOf(session: Session | undefined): SessionLead | undefined {
  return session?.lead ?? undefined;
}

export function leadTerminal(session: Session | undefined): number | undefined {
  return leadOf(session)?.terminal ?? undefined;
}

export function sessionLedBy(environment: EnvironmentData | undefined, terminal: number): Session | undefined {
  return (environment?.sessions ?? []).find((session) => leadTerminal(session) === terminal);
}

export function workersOf(session: Session | undefined): Worker[] {
  return leadOf(session)?.workers ?? [];
}

function nodeOf(environment: EnvironmentData | undefined, terminal: number): TerminalNode | undefined {
  return environment?.nodes.find((node) => node.id === terminal);
}

function sessionOf(environment: EnvironmentData | undefined, id: number | null | undefined): Session | undefined {
  return id == null ? undefined : (environment?.sessions ?? []).find((known) => known.id === id);
}

function agentOf(environment: EnvironmentData | undefined, terminal: number): AgentRef | undefined {
  return environment ? { environment: environment.name, terminal } : undefined;
}

export function askFor(asks: readonly PendingAsk[], agent: AgentRef | undefined): PendingAsk | undefined {
  if (!agent) return undefined;
  return asks.find((ask) => ask.agent.environment === agent.environment && ask.agent.terminal === agent.terminal);
}

export function latestActivity(messages: readonly ChatMessage[]): string | undefined {
  for (let index = messages.length - 1; index >= 0; index -= 1) {
    const parts = messages[index]?.parts ?? [];
    for (let at = parts.length - 1; at >= 0; at -= 1) {
      const part = parts[at];
      if (!part) continue;
      if ("tool" in part) return `${part.tool.name} ${part.tool.summary}`.trim();
      if ("text" in part) {
        const line = part.text
          .split("\n")
          .map((known) => known.trim())
          .filter((known) => known.length > 0)
          .at(-1);
        if (line) return line;
      }
    }
  }
  return undefined;
}

export function shownActivity(chat: ChatView | undefined): string {
  if (chat?.state?.launch === "starting") return STARTING_LABEL;
  return latestActivity(chat?.messages ?? []) ?? "";
}

export function totalTokens(spend: Spend): number {
  return spend.tokens.input + spend.tokens.output + spend.tokens.cache_read + spend.tokens.cache_write;
}

export function formatTokens(tokens: number): string {
  if (tokens < TOKEN_SCALE) return String(tokens);
  let value = tokens;
  let unit = 0;
  while (value >= TOKEN_SCALE && unit < TOKEN_UNITS.length - 1) {
    value /= TOKEN_SCALE;
    unit += 1;
  }
  return `${value.toFixed(TOKEN_DECIMALS).replace(/\.0$/, "")}${TOKEN_UNITS[unit]}`;
}

export function formatUsd(cost: number): string {
  if (cost > 0 && cost < 1 / 10 ** USD_DECIMALS) return BELOW_A_CENT;
  return `${USD_PREFIX}${cost.toFixed(USD_DECIMALS)}`;
}

export function spendCaption(spend: Spend | undefined): string | null {
  if (!spend) return null;
  const tokens = totalTokens(spend);
  if (tokens === 0 && spend.cost === 0) return null;
  return `${formatUsd(spend.cost)}${SPEND_SEPARATOR}${formatTokens(tokens)}${TOKENS_SUFFIX}`;
}

export function workerAskFor(environment: EnvironmentData | undefined, terminal: number, asks: readonly PendingAsk[]): PendingAsk | undefined {
  return askFor(asks, agentOf(environment, terminal));
}

export function workerState(item: WorkerItem): AgentState | undefined {
  return item.ask ? "WaitingForInput" : item.state;
}

export function workerItem(
  environment: EnvironmentData | undefined,
  worker: Worker,
  asks: readonly PendingAsk[],
): WorkerItem {
  const session = sessionOf(environment, worker.session);
  const node = nodeOf(environment, worker.terminal);
  const open = worker.session != null && node !== undefined;
  const ask = open ? workerAskFor(environment, worker.terminal, asks) : undefined;
  return {
    worker,
    terminal: worker.terminal,
    task: worker.task.trim() || NO_TASK,
    open,
    node,
    state: open ? node.state : undefined,
    shownState: ask ? "WaitingForInput" : open ? node.state : undefined,
    needsYou: ask !== undefined,
    activity: open ? "" : CLOSED_LABEL,
    ask,
    spent: spendCaption(worker.spent),
    group: worker.reopen?.group ?? session?.group ?? null,
    session,
    reopenable: worker.reopen != null,
  };
}

export function workerItems(
  environment: EnvironmentData | undefined,
  session: Session | undefined,
  asks: readonly PendingAsk[],
  chats?: Record<string, ChatView>,
): WorkerItem[] {
  if (!environment || !session) return [];
  return workersOf(session).map((worker) => {
    const item = workerItem(environment, worker, asks);
    return chats ? withActivity(item, environment, chats) : item;
  });
}

function withActivity(item: WorkerItem, environment: EnvironmentData, chats: Record<string, ChatView>): WorkerItem {
  if (!item.open) return item;
  const chat = chats[chatKey({ environment: environment.name, terminal: item.terminal })];
  return { ...item, activity: shownActivity(chat) };
}

export function groupWorkerItems(
  environment: EnvironmentData | undefined,
  group: GroupId | null,
  asks: readonly PendingAsk[],
  chats?: Record<string, ChatView>,
): WorkerItem[] {
  if (!environment) return [];
  return (environment.sessions ?? [])
    .filter((session) => session.group === group)
    .flatMap((session) => workerItems(environment, session, asks, chats));
}

export function workerWorktree(environment: EnvironmentData | undefined, worker: Worker): TerminalGroup | undefined {
  const session = sessionOf(environment, worker.session);
  const group = worker.reopen?.group ?? session?.group ?? null;
  return group == null ? undefined : environment?.groups.find((known) => known.id === group);
}

export function hasWorkingWorkers(environment: EnvironmentData | undefined, session: Session | undefined): boolean {
  return workersOf(session).some((worker) => {
    const item = workerItem(environment, worker, []);
    return item.open && item.state !== undefined && WORKING_STATES.has(item.state);
  });
}

export function leadEnding(
  environment: EnvironmentData | undefined,
  session: Session | undefined,
  kind: LeadEndingKind,
): LeadEnding {
  const workers = workerItems(environment, session, []);
  const working = workers.some((worker) => worker.open && worker.state !== undefined && WORKING_STATES.has(worker.state));
  return {
    title: STOP_TITLE,
    warning: working ? (kind === "close_session" ? CLOSE_SESSION_WARNING : STOP_WARNING) : null,
    working,
    workers,
  };
}

export function endingWarning(kind: LeadEndingKind): string {
  return kind === "close_session" ? CLOSE_SESSION_WARNING : STOP_WARNING;
}

function unescape(text: string): string {
  return text.split(ESCAPE).join("");
}

function spawnedWorker(command: string, workers: readonly WorkerItem[]): WorkerItem | undefined {
  if (workers.length === 0) return undefined;
  const plain = unescape(command);
  if (!plain.includes(HOST_CLI_PROGRAM) || !plain.includes(SPAWN_VERB)) return undefined;
  return workers.find((worker) => plain.includes(unescape(worker.task.trim())));
}

export function workerCardSpots(message: ChatMessage, workers: readonly WorkerItem[]): WorkerSpot[] {
  if (message.speaker === "user") return [];
  const spots = new Map<number, WorkerSpot>();
  message.parts.forEach((part, at) => {
    if (!("tool" in part)) return;
    const call = part.tool;
    if (call.kind !== "Shell") return;
    const output = call.id ? message.tool_outputs[call.id] : undefined;
    if (output?.failure != null) return;
    const item = spawnedWorker(call.summary, workers);
    if (!item) return;
    spots.delete([...spots.entries()].find(([, spot]) => spot.item.terminal === item.terminal)?.[0] ?? -1);
    spots.set(at, { at, call, item });
  });
  return [...spots.values()];
}

export function toolRequest(tool: string, kind: string): string {
  const request = TOOL_REQUEST[kind];
  return request ? `${request} ${tool}?` : `Allow ${tool}?`;
}

export function askPhrase(ask: PendingAsk): string {
  const kind = ask.kind;
  if ("permission" in kind) return toolRequest(kind.permission.tool, kind.permission.kind);
  if ("acp_permission" in kind) {
    return `${kind.acp_permission.tool.name}${SUBJECT_SEPARATOR}${kind.acp_permission.tool.summary}`.trim();
  }
  if ("questions" in kind) {
    return kind.questions.map((question) => question.question.trim()).filter((text) => text.length > 0).join(QUESTION_SEPARATOR);
  }
  if ("url" in kind) return `${kind.url.agent} wants to open a link`;
  const line = kind.plan.plan
    .split("\n")
    .map((text) => text.trim().replace(/^#+/, "").trim())
    .find((text) => text.length > 0);
  return line ?? "";
}

export function askChoices(ask: PendingAsk): WorkerAskChoice[] {
  const kind = ask.kind;
  if ("permission" in kind) {
    const choices: WorkerAskChoice[] = [{ label: ALLOW_LABEL, answer: "allow", rejecting: false }];
    if (ask.can_allow_always) choices.push({ label: ALLOW_ALWAYS_LABEL, answer: "allow_always", rejecting: false });
    choices.push({ label: DENY_LABEL, answer: { deny: { message: DEFAULT_DENY } }, rejecting: true });
    return choices;
  }
  if ("acp_permission" in kind) {
    return kind.acp_permission.options.map((option) => ({
      label: option.name,
      answer: { chosen: option.id },
      rejecting: option.kind.startsWith("reject"),
    }));
  }
  if ("url" in kind) {
    return [{ label: DENY_LABEL, answer: { deny: { message: DEFAULT_DENY } }, rejecting: true }];
  }
  if ("plan" in kind) {
    return [
      { label: APPROVE_ACCEPT_EDITS_LABEL, answer: { approve_plan: { mode: "acceptEdits" } }, rejecting: false },
      { label: APPROVE_AUTO_LABEL, answer: { approve_plan: { mode: "auto" } }, rejecting: false },
      { label: APPROVE_MANUAL_LABEL, answer: { approve_plan: { mode: "manual" } }, rejecting: false },
      { label: KEEP_PLANNING_LABEL, answer: { deny: { message: KEEP_PLANNING } }, rejecting: true },
    ];
  }
  return [];
}

export function hasChoices(ask: PendingAsk): boolean {
  return !("questions" in ask.kind);
}

export function delegationState(asks: readonly PendingAsk[], permissions: readonly PairingPermission[]): DelegationState {
  return { canAnswer: permissions.includes("answer"), pending: asks.length };
}

export function workerHarness(worker: Worker): AgentPreset | undefined {
  return worker.reopen?.harness;
}

export const STOP_WORKER_TITLE = "Stop this worker?";
export const STOP_WORKER_CONFIRM = "Stop worker";
export const STOP_WORKER_DETAIL = "The worker's turn stops and its chat closes. You can reopen it from its lead.";
export const REMOVE_WORKTREE_TITLE = "Remove this worktree?";
export const REMOVE_WORKTREE_CONFIRM = "Remove worktree";
export const REMOVE_WORKTREE_DETAIL = "The worker is closed. Its worktree is removed from disk; commits that are not merged may be lost.";
