import type { CodeDiagnostic } from "../../protocol/CodeDiagnostic";
import type { DiagnosticSeverity } from "../../protocol/DiagnosticSeverity";
import type { TokenText } from "./tokenText";

export type InlineProblem = {
  start: number;
  end: number;
  severity: DiagnosticSeverity;
};

export type CodeRun<T extends TokenText = TokenText> = {
  text: string;
  token?: T;
  severity?: DiagnosticSeverity;
};

const SEVERITY_RANK: Record<DiagnosticSeverity, number> = { error: 3, warning: 2, information: 1, hint: 0 };

function lineLength(lines: readonly string[], line: number): number {
  return lines[line]?.length ?? 0;
}

function expandEmpty(start: number, end: number, length: number): [number, number] {
  if (end > start || length === 0) return [start, end];
  const from = Math.min(start, length - 1);
  return [from, from + 1];
}

export function inlineProblems(diagnostics: readonly CodeDiagnostic[], lines: readonly string[]): Map<number, InlineProblem[]> {
  const problems = new Map<number, InlineProblem[]>();
  for (const diagnostic of diagnostics) {
    const first = Math.max(diagnostic.range.start.line, 0);
    const last = Math.min(diagnostic.range.end.line, lines.length - 1);
    for (let line = first; line <= last; line += 1) {
      const length = lineLength(lines, line);
      const from = line === diagnostic.range.start.line ? diagnostic.range.start.character : 0;
      const to = line === diagnostic.range.end.line ? diagnostic.range.end.character : length;
      const [start, end] = expandEmpty(Math.max(0, Math.min(from, length)), Math.max(0, Math.min(to, length)), length);
      if (end <= start) continue;
      const known = problems.get(line) ?? [];
      known.push({ start, end, severity: diagnostic.severity });
      problems.set(line, known);
    }
  }
  for (const known of problems.values()) known.sort((left, right) => left.start - right.start || right.end - left.end);
  return problems;
}

function severityAt(marks: readonly (DiagnosticSeverity | undefined)[], index: number): DiagnosticSeverity | undefined {
  return marks[index];
}

function markRange(marks: (DiagnosticSeverity | undefined)[], problem: InlineProblem, offset: number): void {
  const from = Math.max(problem.start - offset, 0);
  const to = Math.min(problem.end - offset, marks.length);
  for (let index = from; index < to; index += 1) {
    const current = marks[index];
    if (current === undefined || SEVERITY_RANK[problem.severity] > SEVERITY_RANK[current]) marks[index] = problem.severity;
  }
}

function runsFromMarks(text: string, marks: readonly (DiagnosticSeverity | undefined)[], token?: TokenText): CodeRun[] {
  const runs: CodeRun[] = [];
  for (let index = 0; index < text.length; index += 1) {
    const severity = severityAt(marks, index);
    const last = runs[runs.length - 1];
    if (last && last.severity === severity && last.token === token) {
      last.text += text[index] ?? "";
      continue;
    }
    runs.push({ text: text[index] ?? "", token, severity });
  }
  return runs;
}

function tokenRuns<T extends TokenText>(token: T, problem: readonly InlineProblem[], offset: number): CodeRun<T>[] {
  const marks = new Array<DiagnosticSeverity | undefined>(token.content.length);
  for (const known of problem) markRange(marks, known, offset);
  return runsFromMarks(token.content, marks, token) as CodeRun<T>[];
}

export function lineRuns<T extends TokenText>(
  line: string,
  tokens: readonly T[] | undefined,
  problems: readonly InlineProblem[],
): CodeRun<T>[] {
  if (problems.length === 0) {
    if (tokens) return tokens.map((token) => ({ text: token.content, token }));
    return line === "" ? [] : [{ text: line }];
  }
  if (!tokens) {
    const marks = new Array<DiagnosticSeverity | undefined>(line.length);
    for (const problem of problems) markRange(marks, problem, 0);
    return runsFromMarks(line, marks) as CodeRun<T>[];
  }
  const runs: CodeRun<T>[] = [];
  let offset = 0;
  for (const token of tokens) {
    runs.push(...tokenRuns(token, problems, offset));
    offset += token.content.length;
  }
  return runs;
}
