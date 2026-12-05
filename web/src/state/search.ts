import type { Answer } from "../protocol/Answer";
import type { FileMatches } from "../protocol/FileMatches";
import type { FoundLine } from "../protocol/FoundLine";
import type { ProjectMatches } from "../protocol/ProjectMatches";
import type { ProjectQuery } from "../protocol/ProjectQuery";
import type { ReplacedFile } from "../protocol/ReplacedFile";
import type { ReplaceUndo } from "../protocol/ReplaceUndo";
import type { UndoOutcome } from "../protocol/UndoOutcome";

export const SEARCH_DELAY_MS = 180;
export const UNDO_LIMIT_BYTES = 16 * 1024 * 1024;
export const SEARCHING_TEXT = "Searching…";
export const NO_RESULTS_TEXT = "No results";
export const TRUNCATED_NOTICE =
  "The search stopped at its result limit, so Replace all would miss some files; narrow it with the files to include or exclude first";
export const NO_UNDO_TEXT = "This replacement is too large to undo; review it with git";

const ONE_RESULT = "result";
const MANY_RESULTS = "results";
const ONE_FILE = "file";
const MANY_FILES = "files";
const ONE_MATCH = "match";
const MANY_MATCHES = "matches";
const MORE_RESULTS_SUFFIX = ", more not shown";
const REPLACED_TEXT = "Replaced";
const OCCURRENCES_TEXT = "occurrences in";
const CHANGED_LINES_TEXT = "lines changed since the search were left as they are";
const FAILED_TEXT = "Could not replace in";
const RESTORED_TEXT = "Restored";
const UNDO_CHANGED_TEXT = "edited since the replacement were left as they are";
const UNDO_FAILED_TEXT = "Could not restore";
const CONTEXT_BEFORE = 24;
const MAX_SHOWN_CHARS = 240;
const GLOB_SEPARATOR = ",";
const PATH_SEPARATORS = ["/", "\\"];

export type ReplacePlan = { files: number; matches: number };

export type ReplaceReport = {
  replaced: number;
  files: number;
  changedLines: number;
  failures: string[];
  undos: ReplaceUndo[];
};

export type UndoReport = {
  restored: number;
  changedSince: number;
  failures: string[];
};

export type ReplacedOutcome = { Ok: ReplacedFile } | { Err: string };
export type UndoneOutcome = { Ok: UndoOutcome } | { Err: string };

export type PreviewMark = "found" | "removed" | "inserted";
export type PreviewPart = { text: string; mark?: PreviewMark };

export type SearchState = {
  pattern: string;
  replacement: string;
  caseSensitive: boolean;
  wholeWord: boolean;
  regex: boolean;
  include: string;
  exclude: string;
  matches: ProjectMatches | undefined;
  searching: boolean;
  failure: string | undefined;
  collapsed: ReadonlySet<string>;
  undos: readonly ReplaceUndo[] | undefined;
  replacing: boolean;
};

export function emptySearch(): SearchState {
  return {
    pattern: "",
    replacement: "",
    caseSensitive: false,
    wholeWord: false,
    regex: false,
    include: "",
    exclude: "",
    matches: undefined,
    searching: false,
    failure: undefined,
    collapsed: new Set(),
    undos: undefined,
    replacing: false,
  };
}

export function parseGlobs(text: string): string[] {
  return text
    .split(GLOB_SEPARATOR)
    .map((glob) => glob.trim())
    .filter((glob) => glob !== "");
}

export function searchQuery(state: SearchState): ProjectQuery {
  return {
    pattern: state.pattern.trim(),
    syntax: state.regex ? "regex" : "literal",
    case: state.caseSensitive ? "sensitive" : "insensitive",
    word: state.wholeWord ? "whole_word" : "anywhere",
    include: parseGlobs(state.include),
    exclude: parseGlobs(state.exclude),
  };
}

export function queryKey(query: ProjectQuery): string {
  return JSON.stringify(query);
}

export function fileMatchCount(file: FileMatches): number {
  return file.lines.reduce((count, line) => count + line.matches.length, 0);
}

export function totalMatches(matches: ProjectMatches | undefined): number {
  return matches ? matches.files.reduce((count, file) => count + fileMatchCount(file), 0) : 0;
}

export function resultSummary(matches: ProjectMatches): string {
  const count = totalMatches(matches);
  const files = matches.files.length;
  const results = count === 1 ? ONE_RESULT : MANY_RESULTS;
  const fileWord = files === 1 ? ONE_FILE : MANY_FILES;
  const more = matches.truncated ? MORE_RESULTS_SUFFIX : "";
  return `${count} ${results} in ${files} ${fileWord}${more}`;
}

export function statusText(state: SearchState): string | undefined {
  if (state.searching) return SEARCHING_TEXT;
  if (state.failure !== undefined) return state.failure;
  if (!state.matches) return undefined;
  if (state.matches.files.length === 0) return NO_RESULTS_TEXT;
  return resultSummary(state.matches);
}

export function toggleCollapsed(collapsed: ReadonlySet<string>, path: string): ReadonlySet<string> {
  const next = new Set(collapsed);
  if (next.has(path)) next.delete(path);
  else next.add(path);
  return next;
}

export function collapseAll(files: readonly FileMatches[]): ReadonlySet<string> {
  return new Set(files.map((file) => file.path));
}

export function expandAll(): ReadonlySet<string> {
  return new Set();
}

export function dismissFile(matches: ProjectMatches, path: string): ProjectMatches {
  return { ...matches, files: matches.files.filter((file) => file.path !== path) };
}

export function fileNameOf(path: string): string {
  const at = lastSeparator(path);
  return path.slice(at + 1);
}

export function folderOf(path: string): string {
  const at = lastSeparator(path);
  return at < 0 ? "" : path.slice(0, at);
}

function lastSeparator(path: string): number {
  return Math.max(...PATH_SEPARATORS.map((separator) => path.lastIndexOf(separator)));
}

export function planReplaceAll(matches: ProjectMatches | undefined): ReplacePlan | undefined {
  if (!matches || matches.truncated) return undefined;
  const plan = { files: matches.files.length, matches: totalMatches(matches) };
  return plan.matches > 0 ? plan : undefined;
}

export function planReplaceFile(file: FileMatches): ReplacePlan {
  return { files: 1, matches: fileMatchCount(file) };
}

export function planQuestion(plan: ReplacePlan): string {
  const matchWord = plan.matches === 1 ? ONE_MATCH : MANY_MATCHES;
  const fileWord = plan.files === 1 ? ONE_FILE : MANY_FILES;
  return `Replace ${plan.matches} ${matchWord} in ${plan.files} ${fileWord}?`;
}

export function planStillHolds(plan: ReplacePlan, matches: ProjectMatches | undefined): boolean {
  const current = planReplaceAll(matches);
  return current !== undefined && current.files === plan.files && current.matches === plan.matches;
}

export function replaceOutcomes(answer: Answer): readonly ReplacedOutcome[] | undefined {
  return answer.kind === "replaced" ? answer.files : undefined;
}

export function undoOutcomes(answer: Answer): readonly UndoneOutcome[] | undefined {
  return answer.kind === "undone" ? answer.outcomes : undefined;
}

export function replacementReport(paths: readonly string[], outcomes: readonly ReplacedOutcome[]): ReplaceReport {
  const report: ReplaceReport = { replaced: 0, files: 0, changedLines: 0, failures: [], undos: [] };
  const count = Math.min(paths.length, outcomes.length);
  for (let at = 0; at < count; at += 1) {
    const outcome = outcomes[at];
    if (!outcome) continue;
    if ("Err" in outcome) {
      report.failures.push(`${paths[at]}: ${outcome.Err}`);
      continue;
    }
    report.replaced += outcome.Ok.outcome.replaced;
    report.changedLines += outcome.Ok.outcome.changed_lines;
    if (outcome.Ok.outcome.replaced > 0) report.files += 1;
    if (outcome.Ok.undo) report.undos.push(outcome.Ok.undo);
  }
  return report;
}

export function replacementMessages(report: ReplaceReport, undoKept: boolean): string[] {
  const fileWord = report.files === 1 ? ONE_FILE : MANY_FILES;
  const messages = [`${REPLACED_TEXT} ${report.replaced} ${OCCURRENCES_TEXT} ${report.files} ${fileWord}`];
  if (report.changedLines > 0) messages.push(`${report.changedLines} ${CHANGED_LINES_TEXT}`);
  for (const failure of report.failures) messages.push(`${FAILED_TEXT} ${failure}`);
  if (report.replaced > 0 && !undoKept) messages.push(NO_UNDO_TEXT);
  return messages;
}

export function utf8Size(text: string): number {
  let size = 0;
  for (const character of text) size += codePointSize(character.codePointAt(0) ?? 0);
  return size;
}

export function boundedUndos(undos: readonly ReplaceUndo[]): readonly ReplaceUndo[] | undefined {
  const size = undos.reduce((total, undo) => total + utf8Size(undo.before) + utf8Size(undo.after), 0);
  return undos.length > 0 && size <= UNDO_LIMIT_BYTES ? undos : undefined;
}

export function undoReport(paths: readonly string[], outcomes: readonly UndoneOutcome[]): UndoReport {
  const report: UndoReport = { restored: 0, changedSince: 0, failures: [] };
  const count = Math.min(paths.length, outcomes.length);
  for (let at = 0; at < count; at += 1) {
    const outcome = outcomes[at];
    if (!outcome) continue;
    if ("Err" in outcome) {
      report.failures.push(`${paths[at]}: ${outcome.Err}`);
      continue;
    }
    if (outcome.Ok === "restored") report.restored += 1;
    else report.changedSince += 1;
  }
  return report;
}

export function undoMessages(report: UndoReport): string[] {
  const fileWord = report.restored === 1 ? ONE_FILE : MANY_FILES;
  const messages = [`${RESTORED_TEXT} ${report.restored} ${fileWord}`];
  if (report.changedSince > 0) {
    const changedWord = report.changedSince === 1 ? ONE_FILE : MANY_FILES;
    messages.push(`${report.changedSince} ${changedWord} ${UNDO_CHANGED_TEXT}`);
  }
  for (const failure of report.failures) messages.push(`${UNDO_FAILED_TEXT} ${failure}`);
  return messages;
}

export function utf16Offset(text: string, bytes: number): number {
  if (bytes <= 0) return 0;
  let seen = 0;
  for (let at = 0; at < text.length; ) {
    const codePoint = text.codePointAt(at) ?? 0;
    seen += codePointSize(codePoint);
    at += codePoint > 0xffff ? 2 : 1;
    if (seen >= bytes) return at;
  }
  return text.length;
}

export function linePreview(found: FoundLine, replacement: string | undefined): PreviewPart[] {
  const spans = found.matches.map((range) => ({
    start: utf16Offset(found.text, range.start),
    end: utf16Offset(found.text, range.end),
  }));
  const indent = found.text.length - found.text.trimStart().length;
  const first = spans[0]?.start ?? indent;
  const start = Math.min(Math.max(indent, first - CONTEXT_BEFORE), first);
  const parts: PreviewPart[] = [];
  let from = start;
  let shown = 0;
  for (const span of spans) {
    if (span.start < start) continue;
    const kept = found.text.slice(from, span.start);
    if (shown + kept.length >= MAX_SHOWN_CHARS) break;
    shown = pushPreview(parts, kept, undefined, shown);
    const matched = found.text.slice(span.start, span.end);
    shown = pushPreview(parts, matched, replacement === undefined ? "found" : "removed", shown);
    if (replacement !== undefined) shown = pushPreview(parts, replacement, "inserted", shown);
    from = span.end;
  }
  const rest = found.text.slice(from).trimEnd();
  pushPreview(parts, rest.slice(0, Math.max(0, MAX_SHOWN_CHARS - shown)), undefined, shown);
  return parts;
}

export function previewText(parts: readonly PreviewPart[]): string {
  return parts.map((part) => part.text).join("");
}

function pushPreview(parts: PreviewPart[], text: string, mark: PreviewMark | undefined, shown: number): number {
  if (text === "") return shown;
  const last = parts.at(-1);
  if (last && last.mark === mark) last.text += text;
  else parts.push({ text, mark });
  return shown + text.length;
}

function codePointSize(codePoint: number): number {
  if (codePoint <= 0x7f) return 1;
  if (codePoint <= 0x7ff) return 2;
  if (codePoint <= 0xffff) return 3;
  return 4;
}
