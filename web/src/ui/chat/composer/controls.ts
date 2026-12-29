import type { Effort } from "../../../protocol/Effort";
import type { PermissionMode } from "../../../protocol/PermissionMode";

export const PERMISSION_MODES: readonly PermissionMode[] = ["manual", "acceptEdits", "plan", "auto"];

const PERMISSION_LABEL: Record<PermissionMode, string> = {
  manual: "Manual",
  acceptEdits: "Accept edits",
  plan: "Plan",
  auto: "Auto",
  dontAsk: "Don't ask",
  bypassPermissions: "Bypass",
};

const EFFORT_LABEL: Record<Effort, string> = {
  minimal: "Minimal",
  low: "Low",
  medium: "Medium",
  high: "High",
  xhigh: "Extra high",
  max: "Max",
  ultra: "Ultra",
};

const EFFORT_MEANING: Record<Effort, string> = {
  minimal: "Answers almost at once, with barely any reasoning",
  low: "Quick answers with light reasoning",
  medium: "Balances speed and depth",
  high: "Reasons longer before answering",
  xhigh: "Deep reasoning for hard problems",
  max: "The most reasoning the model allows per turn",
  ultra: "The longest reasoning, for the hardest tasks",
};

const DEFAULT_EFFORT_LABEL = "Default";
const DEFAULT_MODE: PermissionMode = "manual";
const WINDOW_MILLION = 1_000_000;
const WINDOW_THOUSAND = 1_000;
const CONTEXT_WARN_PERCENT = 80;

export const EFFORT_BARS = 4;

export type EffortTrigger = "hidden" | "disabled" | "enabled";
export type SendState = "stop" | "idle" | "ready";

export function permissionLabel(mode: PermissionMode | null | undefined): string {
  return PERMISSION_LABEL[mode ?? DEFAULT_MODE];
}

export function effortLabel(effort: Effort | null | undefined): string {
  return effort ? EFFORT_LABEL[effort] : DEFAULT_EFFORT_LABEL;
}

export function effortMeaning(effort: Effort): string {
  return EFFORT_MEANING[effort];
}

export function effortTrigger(offersEffort: boolean, steps: number): EffortTrigger {
  if (!offersEffort) return "hidden";
  return steps > 1 ? "enabled" : "disabled";
}

export function litBars(position: number | undefined, steps: number): number {
  if (position === undefined) return 0;
  return Math.max(1, Math.ceil((position * EFFORT_BARS) / Math.max(steps - 1, 1)));
}

export function meterStep(efforts: readonly Effort[], effort: Effort | null): number | undefined {
  const at = effort ? efforts.indexOf(effort) : -1;
  return at >= 0 ? at : undefined;
}

export function sendState(empty: boolean, working: boolean): SendState {
  if (empty) return working ? "stop" : "idle";
  return "ready";
}

export function windowLabel(tokens: number): string {
  if (tokens >= WINDOW_MILLION && tokens % WINDOW_MILLION === 0) return `${tokens / WINDOW_MILLION}M`;
  if (tokens >= WINDOW_THOUSAND) return `${Math.floor(tokens / WINDOW_THOUSAND)}K`;
  return String(tokens);
}

export function contextWarns(percent: number): boolean {
  return percent >= CONTEXT_WARN_PERCENT;
}
