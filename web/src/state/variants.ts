import type { AgentPreset } from "../protocol/AgentPreset";
import type { AppEvent } from "../protocol/AppEvent";
import type { DiffSummary } from "../protocol/DiffSummary";
import type { ProjectTask } from "../protocol/ProjectTask";
import type { Spend } from "../protocol/Spend";
import type { TestVerdict } from "../protocol/TestVerdict";
import type { Variant } from "../protocol/Variant";
import type { VariantRun } from "../protocol/VariantRun";
import type { VariantSpec } from "../protocol/VariantSpec";
import type { VariantsOrder } from "../protocol/VariantsOrder";
import type { WinnerOutcome } from "../protocol/WinnerOutcome";
import { harnessLabel } from "./harnesses";
import { formatTokens, formatUsd, totalTokens } from "./workers";

export const NO_GROUP_TEXT = "Select a group to compare variants of a task";
export const NO_RUNS_TEXT = "No variant runs in this group yet";
export const NO_DIFF_TEXT = "No diff yet";
export const NO_TESTS_TEXT = "No tests chosen";
export const READY_PREFIX = "Variants of run ";
export const READY_SUFFIX = " are ready to compare";
export const APPLIED_TEXT = "applied onto the base worktree; review and commit it there";
export const KEPT_TEXT = "kept as its session";
export const TOTAL_PREFIX = "Total ";
export const WALL_PREFIX = " · wall time ";
export const RUN_PREFIX = "Run ";
export const FACT_SEPARATOR = " · ";
export const TOKENS_SUFFIX = " tokens";
export const PICK_PREFIX = "Pick ";
export const DISCARD_SUFFIX =
  " as the winner? The other variants are discarded and their worktrees and branches removed.";
export const CONFIRM_LABEL = "Pick the winner";
export const CANCEL_LABEL = "Cancel";
export const NEW_RUN_LABEL = "New run…";
export const RUNNING_FOR = "Running for ";
export const TOOK = "Took ";
export const IN_SEPARATOR = " in ";
export const MORE_FILES_SUFFIX = " more files";
export const FILES_SUFFIX = " files";
export const CHEAPEST_LABEL = "Cheapest";
export const FASTEST_LABEL = "Fastest";
export const OPEN_LABEL = "Open";
export const TEST_LABEL = "Run tests";
export const PICK_LABEL = "Pick";
export const VIEW_TITLE = "Variants";
export const TITLE = "Compare variants";
export const SUBTITLE = "The same task, run by several agents, each in its own worktree";
export const PROMPT_LABEL = "Task";
export const VARIANTS_LABEL = "Variants";
export const TASKS_LABEL = "Tests after each variant finishes";
export const NONE_LABEL = "None";
export const LOADING_TASKS = "Looking for project tasks…";
export const NO_TASKS = "The group has no project tasks";
export const ADD_VARIANT_LABEL = "Add a variant";
export const LAUNCH_LABEL = "Launch variants";
export const PROMPT_PLACEHOLDER = "The task every variant works on";
export const MODEL_PLACEHOLDER = "Model (optional)";
export const INSTRUCTION_PLACEHOLDER = "Extra instruction for this variant (optional)";
export const NO_AGENTS_TEXT =
  "Install Claude Code, Codex, opencode, Antigravity, Command Code or an ACP agent to run variants";
export const INVALID_MODEL_TEXT = "That model name has characters a model id cannot have";
export const EMPTY_PROMPT_TEXT = "Write the task every variant works on";
export const TOO_FEW_TEXT = "Compare at least 2 variants";
export const TOO_MANY_TEXT = "Compare at most 4 variants";
export const TEST_TASK_NAME = "test";
export const PROMPT_ROWS = 5;
export const SHOWN_FILES = 8;
export const MAX_VARIANTS = 4;
export const MIN_VARIANTS = 2;

const ZERO_SPEND: Spend = { tokens: { input: 0, output: 0, cache_read: 0, cache_write: 0 }, cost: 0 };
const MODEL_CHARACTERS = /^[A-Za-z0-9._/:@[\]-]+$/;
const LINE_BREAK = /\r?\n/;
const MINUTE_SECONDS = 60;
const SECONDS_PADDED = 2;
const MILLISECONDS = 1000;
const EMPTY = 0;
const FIRST = 0;

export type VariantSettings = Parameters<typeof harnessLabel>[0];
export type VariantTone = "success" | "error" | "info" | "subtle";
export type DraftRow = { harness: AgentPreset; model: string; instruction: string };
export type RunTotals = {
  cost: number;
  tokens: number;
  wall: number | undefined;
  cheapest: number | undefined;
  fastest: number | undefined;
};
export type DiffFacts = { head: string; files: string[]; more: string | undefined };
export type VariantToast = { level: "success"; text: string };

export function spendOf(variant: Variant): Spend {
  return variant.spent ?? ZERO_SPEND;
}

export function canWin(variant: Variant): boolean {
  return variant.status === "finished" || variant.status === "tested";
}

export function isClosed(variant: Variant): boolean {
  return variant.status === "discarded" || variant.status === "chosen";
}

export function isSettled(variant: Variant): boolean {
  return variant.status !== "launching" && variant.status !== "working" && variant.status !== "testing";
}

export function verdictLabel(verdict: TestVerdict): string {
  if (verdict === "passed") return "Tests passed";
  if (verdict === "failed") return "Tests failed";
  return "Tests could not run";
}

export function statusLabel(variant: Variant): string {
  switch (variant.status) {
    case "launching":
      return "Starting";
    case "working":
      return "Working";
    case "finished":
      return "Finished";
    case "testing":
      return "Running tests";
    case "tested":
      return verdictLabel(variant.verdict);
    case "failed":
      return "Failed";
    case "missing":
      return "Worktree missing";
    case "discarded":
      return "Discarded";
    case "chosen":
      return "Winner";
  }
}

export function statusTone(variant: Variant): VariantTone {
  if (variant.status === "chosen") return "success";
  if (variant.status === "tested") return variant.verdict === "passed" ? "success" : "error";
  if (variant.status === "failed" || variant.status === "missing") return "error";
  if (variant.status === "launching" || variant.status === "working" || variant.status === "testing") return "info";
  return "subtle";
}

export function variantLabel(variant: Variant, settings: VariantSettings): string {
  const harness = harnessLabel(settings, variant.spec.harness);
  const model = variant.spec.model ? `${FACT_SEPARATOR}${variant.spec.model}` : "";
  return `#${variant.id} ${harness}${model}`;
}

export function durationText(seconds: number): string {
  const shown = Math.max(EMPTY, Math.floor(seconds));
  if (shown < MINUTE_SECONDS) return `${shown}s`;
  const minutes = Math.floor(shown / MINUTE_SECONDS);
  const rest = shown % MINUTE_SECONDS;
  return `${minutes}m ${String(rest).padStart(SECONDS_PADDED, "0")}s`;
}

export function elapsedSeconds(variant: Variant, now: number): number | undefined {
  if (!variant.started_at) return undefined;
  const end = variant.finished_at?.secs_since_epoch ?? now;
  return Math.max(EMPTY, Math.floor(end - variant.started_at.secs_since_epoch));
}

export function runPhase(run: VariantRun): "running" | "comparing" | "decided" {
  if (run.decision) return "decided";
  return run.variants.every(isSettled) ? "comparing" : "running";
}

export function phaseLabel(run: VariantRun): string {
  const phase = runPhase(run);
  if (phase === "decided") return "Decided";
  if (phase === "comparing") return "Ready to compare";
  return "Running";
}

export function firstPromptLine(prompt: string): string {
  return prompt.trim().split(LINE_BREAK)[FIRST] ?? "";
}

export function runSubtitle(run: VariantRun): string {
  return `${RUN_PREFIX}${run.id}${FACT_SEPARATOR}${phaseLabel(run)}${FACT_SEPARATOR}${firstPromptLine(run.prompt)}`;
}

export function runTotals(run: VariantRun, now: number): RunTotals {
  const cost = run.variants.reduce((sum, variant) => sum + spendOf(variant).cost, EMPTY);
  const tokens = run.variants.reduce((sum, variant) => sum + totalTokens(spendOf(variant)), EMPTY);
  const started = run.variants.flatMap((variant) =>
    variant.started_at ? [variant.started_at.secs_since_epoch] : [],
  );
  const finished = run.variants.flatMap((variant) =>
    variant.started_at ? [variant.finished_at?.secs_since_epoch ?? now] : [],
  );
  const wall =
    started.length === EMPTY
      ? undefined
      : Math.max(EMPTY, Math.max(...finished) - Math.min(...started));
  const contenders = run.variants.filter(
    (variant) => (canWin(variant) || isClosed(variant)) && variant.started_at && variant.finished_at,
  );
  const cheapest = contenders
    .filter((variant) => spendOf(variant).cost > EMPTY)
    .reduce<Variant | undefined>(
      (best, variant) => (!best || spendOf(variant).cost < spendOf(best).cost ? variant : best),
      undefined,
    )?.id;
  const fastest = contenders.reduce<Variant | undefined>((best, variant) => {
    if (!best) return variant;
    return (elapsedSeconds(variant, now) ?? Infinity) < (elapsedSeconds(best, now) ?? Infinity) ? variant : best;
  }, undefined)?.id;
  return { cost, tokens, wall, cheapest, fastest };
}

export function totalsText(totals: RunTotals): string {
  const base = `${TOTAL_PREFIX}${formatUsd(totals.cost)}${FACT_SEPARATOR}${formatTokens(totals.tokens)}${TOKENS_SUFFIX}`;
  return totals.wall === undefined ? base : `${base}${WALL_PREFIX}${durationText(totals.wall)}`;
}

export function spendFacts(spend: Spend | undefined): string {
  const known = spend ?? ZERO_SPEND;
  return `${formatUsd(known.cost)}${FACT_SEPARATOR}${formatTokens(totalTokens(known))}${TOKENS_SUFFIX}`;
}

export function taskText(task: ProjectTask): string {
  return [task.program, ...task.args].join(" ");
}

export function diffFacts(diff: DiffSummary | null | undefined): DiffFacts {
  if (!diff) return { head: NO_DIFF_TEXT, files: [], more: undefined };
  const count = diff.files.length + diff.more_files;
  return {
    head: `${count}${FILES_SUFFIX}${FACT_SEPARATOR}+${diff.added} −${diff.removed}`,
    files: diff.files
      .slice(FIRST, SHOWN_FILES)
      .map((file) => `+${file.added} −${file.removed}  ${file.path}`),
    more: count > SHOWN_FILES ? `${count - SHOWN_FILES}${MORE_FILES_SUFFIX}` : undefined,
  };
}

export function pickQuestion(label: string): string {
  return `${PICK_PREFIX}${label}${DISCARD_SUFFIX}`;
}

export function outcomeLabel(outcome: WinnerOutcome): string {
  return outcome === "keep_worktree"
    ? "Keep its worktree as the session"
    : "Apply its changes onto the base worktree";
}

export function outcomeText(outcome: WinnerOutcome): string {
  return outcome === "keep_worktree" ? KEPT_TEXT : APPLIED_TEXT;
}

export function appEventNotice(
  event: AppEvent,
  runs: readonly VariantRun[] | undefined,
  settings: VariantSettings,
): VariantToast | undefined {
  if (event.kind === "variants_finished") {
    return { level: "success", text: `${READY_PREFIX}${event.run}${READY_SUFFIX}` };
  }
  if (event.kind !== "variant_winner_chosen") return undefined;
  const run = runs?.find((known) => known.id === event.run);
  if (!run) return undefined;
  const variant = run.variants.find((known) => known.id === event.variant);
  const label = variant ? variantLabel(variant, settings) : `#${event.variant}`;
  return { level: "success", text: `${label} ${outcomeText(event.outcome)}` };
}

export function runsForGroup(runs: readonly VariantRun[], group: number): VariantRun[] {
  return runs.filter((run) => run.group === group).sort((left, right) => right.id - left.id);
}

export function latestRun(runs: readonly VariantRun[], group: number): VariantRun | undefined {
  return runsForGroup(runs, group)[EMPTY];
}

export function runForActiveGroup(runs: readonly VariantRun[], group: number): VariantRun | undefined {
  return (
    runs.find((run) => run.variants.some((variant) => variant.worktree?.group === group)) ?? latestRun(runs, group)
  );
}

export function modelProblem(model: string): string | undefined {
  const trimmed = model.trim();
  if (!trimmed) return undefined;
  return MODEL_CHARACTERS.test(trimmed) ? undefined : INVALID_MODEL_TEXT;
}

export function draftProblem(prompt: string, rows: readonly DraftRow[]): string | undefined {
  const model = rows.map((row) => modelProblem(row.model)).find((problem) => problem !== undefined);
  if (model) return model;
  if (!prompt.trim()) return EMPTY_PROMPT_TEXT;
  if (rows.length < MIN_VARIANTS) return TOO_FEW_TEXT;
  if (rows.length > MAX_VARIANTS) return TOO_MANY_TEXT;
  return undefined;
}

export function draftRow(harness: AgentPreset): DraftRow {
  return { harness, model: "", instruction: "" };
}

export function draftRows(harnesses: readonly AgentPreset[], preferred: AgentPreset | undefined): DraftRow[] {
  const first = preferred && harnesses.includes(preferred) ? preferred : harnesses[EMPTY];
  if (!first) return [];
  const second = harnesses.find((harness) => harness !== first) ?? first;
  return [draftRow(first), draftRow(second)];
}

export function addDraftRow(rows: readonly DraftRow[], harness: AgentPreset | undefined): DraftRow[] {
  if (!harness || rows.length >= MAX_VARIANTS) return [...rows];
  return [...rows, draftRow(harness)];
}

export function removeDraftRow(rows: readonly DraftRow[], index: number): DraftRow[] {
  if (rows.length <= MIN_VARIANTS || index < EMPTY || index >= rows.length) return [...rows];
  return rows.filter((_, at) => at !== index);
}

export function launchOrder(
  prompt: string,
  rows: readonly DraftRow[],
  test: ProjectTask | undefined,
): VariantsOrder {
  const variants: VariantSpec[] = rows.map((row) => {
    const model = row.model.trim();
    const instruction = row.instruction.trim();
    return {
      harness: row.harness,
      model: model ? model : null,
      instruction: instruction ? instruction : null,
    };
  });
  return { prompt: prompt.trim(), variants, test: test ?? null };
}

export function nowSeconds(): number {
  return Date.now() / MILLISECONDS;
}
