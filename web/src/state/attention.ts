import type { AttentionKind } from "../protocol/AttentionKind";
import type { AttentionNotice } from "../protocol/AttentionNotice";
import type { AttentionSnapshot } from "../protocol/AttentionSnapshot";
import type { AttentionTarget } from "../protocol/AttentionTarget";
import type { AttentionWaiting } from "../protocol/AttentionWaiting";
import type { RuntimeKey } from "./runtimes";

export type Attention = {
  waiting: AttentionWaiting[];
  history: AttentionNotice[];
};

export const EMPTY_ATTENTION: Attention = { waiting: [], history: [] };

export const ATTENTION_HISTORY_LIMIT = 100;

export type InboxFilter = "all" | AttentionKind;

export const INBOX_FILTERS: readonly { value: InboxFilter; label: string }[] = [
  { value: "all", label: "All" },
  { value: "finished", label: "Finished" },
  { value: "ask", label: "Asks" },
  { value: "permission", label: "Permissions" },
  { value: "error", label: "Errors" },
];

const KIND_RANK: Record<AttentionKind, number> = {
  permission: 0,
  ask: 1,
  error: 2,
  finished: 3,
};

const SECONDS_PER_MINUTE = 60;
const SECONDS_PER_HOUR = 60 * SECONDS_PER_MINUTE;
const SECONDS_PER_DAY = 24 * SECONDS_PER_HOUR;
const NOW_LABEL = "now";

export type InboxRow = {
  runtime: RuntimeKey;
  target: AttentionTarget;
  kind: AttentionKind;
  title: string;
  at: string;
  waiting: boolean;
};

export type InboxEnvironment = {
  name: string;
  nodes: readonly { id: number; title: string }[];
};

export type InboxView = {
  attention: Attention;
  environments?: readonly InboxEnvironment[];
};

export function admits(filter: InboxFilter, kind: AttentionKind): boolean {
  return filter === "all" || filter === kind;
}

export function relativeAge(at: string, now: number): string {
  const seconds = Math.max(0, Math.floor((now - timeOf(at)) / 1000));
  if (seconds < SECONDS_PER_MINUTE) return NOW_LABEL;
  if (seconds < SECONDS_PER_HOUR) return `${Math.floor(seconds / SECONDS_PER_MINUTE)}m`;
  if (seconds < SECONDS_PER_DAY) return `${Math.floor(seconds / SECONDS_PER_HOUR)}h`;
  return `${Math.floor(seconds / SECONDS_PER_DAY)}d`;
}

function titleOf(environments: readonly InboxEnvironment[] | undefined, target: AttentionTarget): string {
  return environments
    ?.find((environment) => environment.name === target.environment)
    ?.nodes.find((node) => node.id === target.terminal)?.title ?? "";
}

export function inboxWaiting(
  views: Readonly<Record<RuntimeKey, InboxView>>,
  filter: InboxFilter,
): InboxRow[] {
  return Object.entries(views)
    .flatMap(([runtime, view]) =>
      view.attention.waiting
        .filter((entry) => admits(filter, entry.kind))
        .map((entry) => ({
          runtime,
          target: entry.target,
          kind: entry.kind,
          title: titleOf(view.environments, entry.target),
          at: entry.since,
          waiting: true,
        })),
    )
    .sort((left, right) => KIND_RANK[left.kind] - KIND_RANK[right.kind] || timeOf(left.at) - timeOf(right.at));
}

export function inboxHistory(
  views: Readonly<Record<RuntimeKey, InboxView>>,
  filter: InboxFilter,
): InboxRow[] {
  return Object.entries(views)
    .flatMap(([runtime, view]) =>
      view.attention.history
        .filter((notice) => admits(filter, notice.kind))
        .map((notice) => ({
          runtime,
          target: notice.target,
          kind: notice.kind,
          title: notice.title,
          at: notice.at,
          waiting: false,
        })),
    )
    .sort((left, right) => timeOf(right.at) - timeOf(left.at));
}

export type AttentionSpot = {
  runtime: RuntimeKey;
  target: AttentionTarget;
  kind: AttentionKind;
  since: string;
};

export type SpotPlace = { runtime?: RuntimeKey; environment: string; terminal: number };

function sameTarget(left: AttentionTarget, right: AttentionTarget): boolean {
  return left.environment === right.environment && left.terminal === right.terminal;
}

function timeOf(at: string): number {
  const parsed = Date.parse(at);
  return Number.isFinite(parsed) ? parsed : 0;
}

function oldestFirst<T extends { since: string }>(entries: readonly T[]): T[] {
  return [...entries].sort((left, right) => timeOf(left.since) - timeOf(right.since));
}

export function attentionFromSnapshot(snapshot: AttentionSnapshot): Attention {
  return { waiting: snapshot.waiting, history: [...snapshot.history].reverse() };
}

export function attentionRaised(attention: Attention, notice: AttentionNotice): Attention {
  const entry: AttentionWaiting = { target: notice.target, kind: notice.kind, since: notice.at };
  return {
    waiting: [...attention.waiting.filter((known) => !sameTarget(known.target, notice.target)), entry],
    history: [notice, ...attention.history].slice(0, ATTENTION_HISTORY_LIMIT),
  };
}

export function attentionLeft(attention: Attention, target: AttentionTarget): Attention {
  return { ...attention, waiting: attention.waiting.filter((known) => !sameTarget(known.target, target)) };
}

export function attentionCleared(attention: Attention): Attention {
  return { ...attention, history: [] };
}

export function mostUrgent(kinds: readonly AttentionKind[]): AttentionKind | undefined {
  return [...kinds].sort((left, right) => KIND_RANK[left] - KIND_RANK[right])[0];
}

export function urgentIn(
  waiting: readonly AttentionWaiting[],
  environment: string,
  terminals: readonly number[],
): AttentionKind | undefined {
  const held = new Set(terminals);
  return mostUrgent(
    waiting
      .filter((entry) => entry.target.environment === environment && held.has(entry.target.terminal))
      .map((entry) => entry.kind),
  );
}

export function spotsOf(views: Readonly<Record<RuntimeKey, { attention: Attention }>>): AttentionSpot[] {
  return oldestFirst(
    Object.entries(views).flatMap(([runtime, view]) =>
      view.attention.waiting.map((entry) => ({ runtime, target: entry.target, kind: entry.kind, since: entry.since })),
    ),
  );
}

function isAt(spot: AttentionSpot, place: SpotPlace): boolean {
  return sameTarget(spot.target, place) && (place.runtime === undefined || spot.runtime === place.runtime);
}

export function nextSpot(spots: readonly AttentionSpot[], current?: SpotPlace): AttentionSpot | undefined {
  const ordered = oldestFirst(spots);
  const first = ordered[0];
  if (!current || !first) return first;
  const at = ordered.findIndex((spot) => isAt(spot, current));
  if (at < 0) return first;
  return ordered[(at + 1) % ordered.length] ?? first;
}
