import type { AgentPreset } from "../protocol/AgentPreset";
import type { LimitAlert } from "../protocol/LimitAlert";
import type { PlanUsage } from "../protocol/PlanUsage";
import type { PlanUsageSettings } from "../protocol/PlanUsageSettings";
import type { Settings } from "../protocol/Settings";
import type { UsageFailure } from "../protocol/UsageFailure";
import type { UsageNote } from "../protocol/UsageNote";
import type { UsageReading } from "../protocol/UsageReading";
import type { UsageShown } from "../protocol/UsageShown";
import type { UsageWindow } from "../protocol/UsageWindow";
import type { WindowSpan } from "../protocol/WindowSpan";
import { harnessLabel } from "./harnesses";

export type UsageTone = "calm" | "warn" | "limit";

export type UsageMeter = { used: number; tone: UsageTone };

export type UsageCell = { text: string; tone: UsageTone };

export type UsageBlock = {
  harness: AgentPreset;
  meter: UsageMeter;
  cells: UsageCell[];
  status?: string;
  stale: boolean;
  tooltip: string;
};

export type UsageBlockInput = {
  harness: AgentPreset;
  reading?: UsageReading | null;
  note?: UsageNote | null;
};

export type UsageFailureCopy = { status: string; hint: string };

export type Usage = UsageShown[];

export const EMPTY_USAGE: Usage = [];

export const PLAN_USAGE_HARNESSES: readonly AgentPreset[] = [
  "ClaudeCode",
  "Codex",
  "Opencode",
  "Antigravity",
  "CommandCode",
];

const FULL_PERCENT = 100;
const DEFAULT_WARN_AT = 80;
const PERCENT = "%";
const DAY_SUFFIX = "d";
const HOUR_SUFFIX = "h";
const MINUTE_SUFFIX = "m";
const UNDER_A_MINUTE = "<1m";
const LINE_BREAK = "\n";
const DETAIL_SEPARATOR = " · ";
const PLAN_LABEL = "Plan";
const RESETS_TEXT = "resets in";
const RESETS_NOW_TEXT = "resets now";
const LIMITED_TEXT = "limited";
const LIMIT_REACHED_TEXT = "Limit reached";
const LIMIT_NEAR_TEXT = "Close to the limit";
const FIVE_HOUR_LABEL = "5 hours";
const WEEKLY_LABEL = "Weekly";
const MONTHLY_LABEL = "Monthly";
const ROLLING_LABEL = "Rolling";
const READING_STATUS = "Reading…";
const READING_HINT = "Reading the subscription usage.";
const SIGNED_OUT_STATUS = "Signed out";
const SIGNED_OUT_HINT = "Sign in to the harness to see its subscription usage.";
const NO_PLAN_STATUS = "No plan";
const NO_PLAN_HINT = "This account has no subscription with usage limits, such as an API key.";
const RATE_LIMITED_STATUS = "Rate limited";
const RATE_LIMITED_HINT = "The harness refused to report usage for now; the app asks again";
const RATE_LIMITED_LATER = "later";
const RATE_LIMITED_IN = "in";
const UNREACHABLE_STATUS = "Not available";
const UNREACHABLE_HINT = "The harness did not answer; the app tries again in a while.";
const UNRECOGNISED_HINT = "The harness answered in a shape this version of the app cannot read.";
const NO_SOURCE_HINT = "Usage cannot be read on this host yet.";
const STARTING_STATUS = "Starting…";
const STARTING_HINT = "Waiting for the harness's server to start before reading its usage.";
const STALE_HINT = "Showing the last reading.";
const SECONDS_PER_MINUTE = 60;
const MINUTES_PER_HOUR = 60;
const HOURS_PER_DAY = 24;
const UNTIMED_ALERT_SECONDS = 30 * 60;
const EMPTY_METER: UsageMeter = { used: 0, tone: "calm" };
const MILLIS_PER_SECOND = 1000;

const SPAN_RANK: Record<string, number> = {
  five_hours: 0,
  rolling: 1,
  weekly: 3,
  monthly: 4,
};

function secondsOf(now: number): number {
  return Math.floor(now / MILLIS_PER_SECOND);
}

export function resetLeft(reset: number, now: number): number {
  return Math.max(0, reset - secondsOf(now));
}

export function leftText(seconds: number): string {
  const minutes = Math.floor(seconds / SECONDS_PER_MINUTE);
  const hours = Math.floor(minutes / MINUTES_PER_HOUR);
  const days = Math.floor(hours / HOURS_PER_DAY);
  if (days > 0) return `${days}${DAY_SUFFIX} ${hours % HOURS_PER_DAY}${HOUR_SUFFIX}`;
  if (hours > 0) return `${hours}${HOUR_SUFFIX} ${minutes % MINUTES_PER_HOUR}${MINUTE_SUFFIX}`;
  if (minutes > 0) return `${minutes}${MINUTE_SUFFIX}`;
  return UNDER_A_MINUTE;
}

export function warnPercentOf(settings: Settings | undefined): number {
  const warnAt = settings?.plan_usage?.warn_at ?? DEFAULT_WARN_AT;
  return Math.min(FULL_PERCENT, Math.max(1, warnAt));
}

export function usageBarShown(settings: Settings | undefined): boolean {
  return (settings?.plan_usage?.indicator ?? "Shown") === "Shown";
}

export function usageSettingsOf(settings: Settings | undefined): PlanUsageSettings {
  return (
    settings?.plan_usage ?? {
      indicator: "Shown",
      warn_at: DEFAULT_WARN_AT,
      auto_resume: "Off",
    }
  );
}

export function toneOf(window: UsageWindow, warnAt: number): UsageTone {
  if (window.limited || window.used >= FULL_PERCENT) return "limit";
  if (window.used >= warnAt) return "warn";
  return "calm";
}

export function windowCell(window: UsageWindow, warnAt: number, now: number): UsageCell {
  const left = window.resets_at === null ? 0 : resetLeft(window.resets_at, now);
  const text = left > 0 ? `${window.used}${PERCENT} ${leftText(left)}` : `${window.used}${PERCENT}`;
  return { text, tone: toneOf(window, warnAt) };
}

export function spanLabel(span: WindowSpan): string {
  if (span === "five_hours") return FIVE_HOUR_LABEL;
  if (span === "weekly") return WEEKLY_LABEL;
  if (span === "monthly") return MONTHLY_LABEL;
  if (span === "rolling") return ROLLING_LABEL;
  if (typeof span === "object" && "lasting" in span) return leftText(span.lasting.secs);
  if (typeof span === "object" && "named" in span) return span.named;
  return ROLLING_LABEL;
}

export function spanRank(span: WindowSpan): number {
  if (typeof span === "string") return SPAN_RANK[span] ?? 5;
  if ("lasting" in span) return 2;
  return 5;
}

export function rankedWindows(usage: PlanUsage): UsageWindow[] {
  return [...usage.windows].sort((left, right) => {
    const scoped = Number(left.scope !== null) - Number(right.scope !== null);
    if (scoped !== 0) return scoped;
    const rank = spanRank(left.span) - spanRank(right.span);
    if (rank !== 0) return rank;
    if (typeof left.span === "object" && typeof right.span === "object" && "lasting" in left.span && "lasting" in right.span) {
      return left.span.lasting.secs - right.span.lasting.secs;
    }
    return 0;
  });
}

export function primaryWindow(usage: PlanUsage): UsageWindow | undefined {
  return rankedWindows(usage)[0];
}

export function alertLeft(alert: LimitAlert, now: number): number {
  return alert.resets_at === null ? 0 : resetLeft(alert.resets_at, now);
}

export function alertIsOver(alert: LimitAlert, now: number): boolean {
  if (alert.resets_at !== null) return alertLeft(alert, now) === 0;
  return secondsOf(now) - alert.heard_at.secs_since_epoch >= UNTIMED_ALERT_SECONDS;
}

export function liveAlert(usage: PlanUsage, now: number): LimitAlert | undefined {
  if (!usage.alert || alertIsOver(usage.alert, now)) return undefined;
  return usage.alert;
}

export function resetText(reset: number, now: number): string {
  const left = resetLeft(reset, now);
  return left === 0 ? RESETS_NOW_TEXT : `${RESETS_TEXT} ${leftText(left)}`;
}

export function windowLine(window: UsageWindow, now: number): string {
  const span = spanLabel(window.span);
  const scope = window.scope === null ? "" : ` (${window.scope})`;
  let line = `${span}${scope} ${window.used}${PERCENT}`;
  if (window.limited) line += `${DETAIL_SEPARATOR}${LIMITED_TEXT}`;
  if (window.resets_at !== null) line += `${DETAIL_SEPARATOR}${resetText(window.resets_at, now)}`;
  return line;
}

export function alertLine(alert: LimitAlert, now: number): string {
  const text = alert.status === "reached" ? LIMIT_REACHED_TEXT : LIMIT_NEAR_TEXT;
  if (alert.resets_at === null) return text;
  return `${text}${DETAIL_SEPARATOR}${resetText(alert.resets_at, now)}`;
}

export function failureCopy(failure: UsageFailure, now: number): UsageFailureCopy {
  if (failure === "signed_out") return { status: SIGNED_OUT_STATUS, hint: SIGNED_OUT_HINT };
  if (failure === "no_subscription") return { status: NO_PLAN_STATUS, hint: NO_PLAN_HINT };
  if (failure === "unreachable") return { status: UNREACHABLE_STATUS, hint: UNREACHABLE_HINT };
  if (failure === "unrecognised") return { status: UNREACHABLE_STATUS, hint: UNRECOGNISED_HINT };
  const retryAt = failure.rate_limited.retry_at;
  const when = retryAt === null ? RATE_LIMITED_LATER : `${RATE_LIMITED_IN} ${leftText(resetLeft(retryAt, now))}`;
  return { status: RATE_LIMITED_STATUS, hint: `${RATE_LIMITED_HINT} ${when}.` };
}

export function usageLines(usage: PlanUsage, label: string, now: number): string[] {
  const title = usage.plan === null ? label : `${label}${DETAIL_SEPARATOR}${PLAN_LABEL}: ${usage.plan}`;
  const alert = liveAlert(usage, now);
  return [
    title,
    ...(alert ? [alertLine(alert, now)] : []),
    ...rankedWindows(usage).map((window) => windowLine(window, now)),
  ];
}

function shownBlock(
  harness: AgentPreset,
  usage: PlanUsage,
  label: string,
  failure: UsageFailure | undefined,
  warnAt: number,
  now: number,
): UsageBlock {
  const alert = liveAlert(usage, now);
  const reached = alert?.status === "reached";
  const primary = primaryWindow(usage);
  const meter = primary
    ? { used: Math.min(FULL_PERCENT, primary.used), tone: reached ? "limit" : toneOf(primary, warnAt) }
    : EMPTY_METER;
  const cells = rankedWindows(usage)
    .filter((window) => window.scope === null)
    .map((window) => windowCell(window, warnAt, now));
  const lines = usageLines(usage, label, now);
  if (failure) {
    lines.push(failureCopy(failure, now).hint);
    lines.push(STALE_HINT);
  }
  return {
    harness,
    meter,
    cells,
    stale: failure !== undefined,
    tooltip: lines.join(LINE_BREAK),
  };
}

function statusBlock(layout: UsageBlockInput, status: string, hint: string, label: string): UsageBlock {
  return {
    harness: layout.harness,
    meter: EMPTY_METER,
    cells: [],
    status,
    stale: true,
    tooltip: `${label}${LINE_BREAK}${hint}`,
  };
}

function pendingBlock(input: UsageBlockInput, label: string): UsageBlock {
  if (input.note === "starting") return statusBlock(input, STARTING_STATUS, STARTING_HINT, label);
  if (input.note === "host_not_ready") return statusBlock(input, UNREACHABLE_STATUS, NO_SOURCE_HINT, label);
  if (input.note && typeof input.note === "object") {
    return statusBlock(input, UNREACHABLE_STATUS, input.note.broken, label);
  }
  return statusBlock(input, READING_STATUS, READING_HINT, label);
}

function detailOf(note: UsageNote | null | undefined): string | undefined {
  return note && typeof note === "object" ? note.broken : undefined;
}

function readingParts(reading: UsageReading): { usage?: PlanUsage; failure?: UsageFailure } {
  if ("fresh" in reading) return { usage: reading.fresh };
  return { usage: reading.failed.last ?? undefined, failure: reading.failed.reason };
}

export function usageBlock(input: UsageBlockInput, warnAt: number, now: number): UsageBlock {
  const label = harnessLabel(undefined, input.harness);
  const detail = detailOf(input.note);
  const parts = input.reading ? readingParts(input.reading) : {};
  let block: UsageBlock;
  if (parts.usage) {
    block = shownBlock(input.harness, parts.usage, label, parts.failure, warnAt, now);
  } else if (parts.failure && detail === undefined) {
    const copy = failureCopy(parts.failure, now);
    block = statusBlock(input, copy.status, copy.hint, label);
  } else {
    return pendingBlock(input, label);
  }
  if (detail !== undefined && block.stale) block.tooltip += `${LINE_BREAK}${detail}`;
  return block;
}
