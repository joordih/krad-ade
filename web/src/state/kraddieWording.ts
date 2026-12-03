import type { KraddieOutcome } from "../protocol/KraddieOutcome";
import type { KraddieRun } from "../protocol/KraddieRun";
import type { KraddieSchedule } from "../protocol/KraddieSchedule";
import type { Trigger } from "../protocol/Trigger";

const DAYS = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"] as const;
const DAY_LABELS: Record<string, string> = {
  mon: "Mon",
  tue: "Tue",
  wed: "Wed",
  thu: "Thu",
  fri: "Fri",
  sat: "Sat",
  sun: "Sun",
};
const PLURAL_DAYS: Record<string, string> = {
  mon: "Mondays",
  tue: "Tuesdays",
  wed: "Wednesdays",
  thu: "Thursdays",
  fri: "Fridays",
  sat: "Saturdays",
  sun: "Sundays",
};
const EVERY_DAY = [...DAYS];
const WORKDAYS = DAYS.slice(0, 5);
const WEEKEND = ["sat", "sun"];
const MANUAL_CUE = "Only when you ask";

const APP_CUES: Record<string, string> = {
  agent_finished: "When an agent wraps up",
  agent_waiting: "When an agent is waiting on you",
  git_changed: "When files in the repository change",
  worktree_created: "When a worktree appears",
  worktree_removed: "When a worktree goes away",
  variants_finished: "When a variants race ends",
};

const OUTCOME_LABELS: Record<string, string> = {
  starting: "Starting",
  working: "Working",
  needs_you: "Needs you",
  finished: "Finished",
  interrupted: "Interrupted when the app closed",
};

export function scheduleSentence(schedule: KraddieSchedule): string {
  if (schedule.kind === "every") {
    const minutes = schedule.minutes;
    if (minutes === 1) return "Every minute";
    if (minutes === 60) return "Every hour";
    if (minutes % 60 === 0) return `Every ${minutes / 60} hours`;
    return `Every ${minutes} minutes`;
  }
  return `${dayPhrase(schedule.days)} at ${schedule.time}`;
}

function dayPhrase(days: readonly string[]): string {
  if (sameDays(days, EVERY_DAY)) return "Daily";
  if (sameDays(days, WORKDAYS)) return "Weekdays";
  if (sameDays(days, WEEKEND)) return "Weekends";
  if (days.length === 1) return PLURAL_DAYS[days[0] ?? ""] ?? "Weekly";
  return days.map((day) => DAY_LABELS[day] ?? day).join(", ");
}

function sameDays(left: readonly string[], right: readonly string[]): boolean {
  return left.length === right.length && right.every((day) => left.includes(day));
}

export function triggerSentence(trigger: Trigger): string {
  if (trigger.kind === "schedule") return scheduleSentence(trigger.schedule);
  if (trigger.kind === "manual") return MANUAL_CUE;
  if (trigger.kind === "app") return APP_CUES[trigger.event] ?? trigger.event;
  return codeHostSentence(trigger.host, trigger.event);
}

function codeHostSentence(host: string, event: string): string {
  const github = host === "Github";
  if (event === "request_opened") return github ? "When a pull request opens" : "When a merge request opens";
  if (event === "ci_failed") return github ? "When GitHub checks turn red" : "When a GitLab pipeline turns red";
  return github ? "When GitHub checks turn green" : "When a GitLab pipeline turns green";
}

export function cuesSummary(triggers: readonly Trigger[] | undefined): string {
  if (!triggers || triggers.length === 0) return MANUAL_CUE;
  const lead = triggerSentence(triggers[0]!);
  return triggers.length === 1 ? lead : `${lead} +${triggers.length - 1} more`;
}

export function nextRunAt(triggers: readonly Trigger[] | undefined, now: Date, last?: KraddieRun): Date | undefined {
  const schedules = (triggers ?? []).flatMap((trigger) => (trigger.kind === "schedule" ? [trigger.schedule] : []));
  const candidates = schedules.flatMap((schedule) => nextOfSchedule(schedule, now, last));
  candidates.sort((left, right) => left.getTime() - right.getTime());
  return candidates[0];
}

function nextOfSchedule(schedule: KraddieSchedule, now: Date, last?: KraddieRun): Date[] {
  if (schedule.kind === "every") {
    const start = last ? timeOf(last.started) : now;
    const step = schedule.minutes * 60_000;
    const next = new Date(start.getTime() + step);
    return [next.getTime() <= now.getTime() ? new Date(now.getTime() + step) : next];
  }
  const [hours, minutes] = schedule.time.split(":").map((part) => Number(part));
  const wanted = schedule.days.length > 0 ? schedule.days : EVERY_DAY;
  const found: Date[] = [];
  for (let ahead = 0; ahead < 8; ahead += 1) {
    const day = new Date(now.getFullYear(), now.getMonth(), now.getDate() + ahead, hours ?? 0, minutes ?? 0, 0, 0);
    if (day.getTime() <= now.getTime()) continue;
    if (wanted.includes(DAYS[(day.getDay() + 6) % 7] ?? "")) found.push(day);
  }
  return found.slice(0, 1);
}

export function timeOf(stamp: { secs_since_epoch: number; nanos_since_epoch: number } | undefined): Date {
  return stamp ? new Date(stamp.secs_since_epoch * 1000 + Math.floor(stamp.nanos_since_epoch / 1_000_000)) : new Date();
}

export function countdown(next: Date | undefined, now: Date): string {
  if (!next) return "waits for its cue";
  const seconds = Math.max(0, Math.round((next.getTime() - now.getTime()) / 1000));
  if (seconds === 0) return "any moment";
  if (seconds < 60) return `in ${seconds}s`;
  if (seconds < 3600) return `in ${Math.floor(seconds / 60)}m ${String(seconds % 60).padStart(2, "0")}s`;
  if (seconds < 86_400) return `in ${Math.floor(seconds / 3600)}h ${String(Math.floor((seconds % 3600) / 60)).padStart(2, "0")}m`;
  return `in ${Math.floor(seconds / 86_400)}d ${Math.floor((seconds % 86_400) / 3600)}h`;
}

export function elapsedLabel(at: Date, now: Date): string {
  const seconds = Math.max(0, Math.round((now.getTime() - at.getTime()) / 1000));
  if (seconds < 60) return "just now";
  if (seconds < 3600) return `${Math.floor(seconds / 60)}m ago`;
  if (seconds < 86_400) return `${Math.floor(seconds / 3600)}h ago`;
  return `${Math.floor(seconds / 86_400)}d ago`;
}

export function outcomeLabel(outcome: KraddieOutcome | undefined): string {
  if (!outcome) return "Not run yet";
  if (outcome.kind === "failed") return outcome.reason || "Failed";
  if (outcome.kind === "refused") {
    return outcome.refusal === "already_running" ? "Skipped: already running" : "Skipped: too many runs at once";
  }
  return OUTCOME_LABELS[outcome.kind] ?? "Unknown";
}
