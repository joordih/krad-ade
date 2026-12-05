import type { CodeDiagnostic } from "../protocol/CodeDiagnostic";
import type { DiagnosticSeverity } from "../protocol/DiagnosticSeverity";
import { environmentDiagnostics, type FileDiagnosticMap } from "./files";

export const SEVERITY_ORDER: readonly DiagnosticSeverity[] = ["error", "warning", "information", "hint"];

export const SEVERITY_LABELS: Record<DiagnosticSeverity, string> = {
  error: "Errors",
  warning: "Warnings",
  information: "Info",
  hint: "Hints",
};

const SEVERITY_RANK: Record<DiagnosticSeverity, number> = {
  error: 4,
  warning: 3,
  information: 2,
  hint: 1,
};

const ROOT_SEPARATOR = "/";
const NO_SEGMENTS = -1;

export type SeverityCounts = Record<DiagnosticSeverity, number> & { total: number };
export type SeverityFilter = "all" | DiagnosticSeverity;
export type ProblemScope = "all" | "file";

export type ProblemEntry = {
  path: string;
  name: string;
  relative: string;
  severity: DiagnosticSeverity;
  message: string;
  source: string | undefined;
  line: number;
  column: number;
};

export type ProblemFile = {
  path: string;
  name: string;
  relative: string;
  problems: ProblemEntry[];
  counts: SeverityCounts;
};

export type ProblemJump = { path: string; line: number; nonce: number };

export const NO_SEVERITY_COUNTS: SeverityCounts = {
  error: 0,
  warning: 0,
  information: 0,
  hint: 0,
  total: 0,
};

function compareText(left: string, right: string): number {
  if (left === right) return 0;
  return left < right ? -1 : 1;
}

function baseOf(root: string): string {
  if (root === ROOT_SEPARATOR) return "";
  return root.endsWith(ROOT_SEPARATOR) ? root.slice(0, -1) : root;
}

function inside(base: string, path: string): boolean {
  return path.startsWith(`${base}${ROOT_SEPARATOR}`);
}

function relativeTo(base: string, path: string): string {
  return path.slice(base.length + 1);
}

function baseName(path: string): string {
  const at = path.lastIndexOf(ROOT_SEPARATOR);
  return at === NO_SEGMENTS ? path : path.slice(at + 1);
}

export function countSeverities(problems: readonly ProblemEntry[]): SeverityCounts {
  const counts: SeverityCounts = { ...NO_SEVERITY_COUNTS };
  for (const problem of problems) {
    counts[problem.severity] += 1;
    counts.total += 1;
  }
  return counts;
}

export function fileCounts(files: readonly ProblemFile[]): SeverityCounts {
  return countSeverities(files.flatMap((file) => file.problems));
}

function compareProblems(left: ProblemEntry, right: ProblemEntry): number {
  return (
    left.line - right.line ||
    left.column - right.column ||
    SEVERITY_RANK[right.severity] - SEVERITY_RANK[left.severity] ||
    compareText(left.message, right.message) ||
    compareText(left.source ?? "", right.source ?? "") ||
    compareText(left.path, right.path)
  );
}

function entryOf(base: string, path: string, diagnostic: CodeDiagnostic): ProblemEntry {
  return {
    path,
    name: baseName(path),
    relative: relativeTo(base, path),
    severity: diagnostic.severity,
    message: diagnostic.message,
    source: diagnostic.source ?? undefined,
    line: diagnostic.range.start.line + 1,
    column: diagnostic.range.start.character + 1,
  };
}

export function problemsByFile(diagnostics: FileDiagnosticMap, environment: string, root: string): ProblemFile[] {
  const base = baseOf(root);
  const files: ProblemFile[] = [];
  for (const known of environmentDiagnostics(diagnostics, environment)) {
    if (!inside(base, known.path)) continue;
    const problems = known.diagnostics.map((diagnostic) => entryOf(base, known.path, diagnostic)).sort(compareProblems);
    if (problems.length === 0) continue;
    files.push({
      path: known.path,
      name: baseName(known.path),
      relative: relativeTo(base, known.path),
      problems,
      counts: countSeverities(problems),
    });
  }
  return files.sort((left, right) => compareText(left.relative, right.relative));
}

export function scopeFiles(files: readonly ProblemFile[], scope: ProblemScope, currentPath: string | undefined): ProblemFile[] {
  if (scope === "all") return [...files];
  if (currentPath === undefined) return [];
  return files.filter((file) => file.path === currentPath);
}

export function filterBySeverity(files: readonly ProblemFile[], severity: SeverityFilter): ProblemFile[] {
  if (severity === "all") return [...files];
  return files
    .map((file) => {
      const problems = file.problems.filter((problem) => problem.severity === severity);
      return { ...file, problems, counts: countSeverities(problems) };
    })
    .filter((file) => file.problems.length > 0);
}

export function visibleProblems(
  files: readonly ProblemFile[],
  severity: SeverityFilter,
  scope: ProblemScope,
  currentPath: string | undefined,
): ProblemFile[] {
  return filterBySeverity(scopeFiles(files, scope, currentPath), severity);
}

export function jumpFor(jump: ProblemJump | undefined, path: string): ProblemJump | undefined {
  return jump?.path === path ? jump : undefined;
}
