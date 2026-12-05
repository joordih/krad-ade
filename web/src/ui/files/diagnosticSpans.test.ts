import { describe, expect, it } from "vitest";
import type { CodeDiagnostic } from "../../protocol/CodeDiagnostic";
import type { DiagnosticSeverity } from "../../protocol/DiagnosticSeverity";
import { inlineProblems, lineRuns } from "./diagnosticSpans";

function diagnostic(
  startLine: number,
  startCharacter: number,
  endLine: number,
  endCharacter: number,
  severity: DiagnosticSeverity = "error",
): CodeDiagnostic {
  return {
    range: { start: { line: startLine, character: startCharacter }, end: { line: endLine, character: endCharacter } },
    severity,
    message: "problem",
    source: "rust-analyzer",
  };
}

describe("inline problem spans", () => {
  it("splits a diagnostic across every line it covers", () => {
    const lines = ["0123456789", "abcdefghij", "ABCDEFGHIJ"];
    const spans = inlineProblems([diagnostic(0, 5, 2, 5)], lines);
    expect(spans.get(0)).toEqual([{ start: 5, end: 10, severity: "error" }]);
    expect(spans.get(1)).toEqual([{ start: 0, end: 10, severity: "error" }]);
    expect(spans.get(2)).toEqual([{ start: 0, end: 5, severity: "error" }]);
  });

  it("clamps, ignores lines past the text and gives empty ranges one character", () => {
    const lines = ["abc", "defg"];
    const spans = inlineProblems(
      [diagnostic(0, 1, 0, 2, "warning"), diagnostic(1, 2, 1, 2, "error"), diagnostic(9, 0, 9, 4)],
      lines,
    );
    expect(spans.get(0)).toEqual([{ start: 1, end: 2, severity: "warning" }]);
    expect(spans.get(1)).toEqual([{ start: 2, end: 3, severity: "error" }]);
    expect(spans.has(9)).toBe(false);
    expect(inlineProblems([diagnostic(0, 9, 0, 12)], ["abc"]).get(0)).toEqual([{ start: 2, end: 3, severity: "error" }]);
    expect(inlineProblems([diagnostic(0, 0, 0, 1)], [""]).size).toBe(0);
  });

  it("slices tokens without losing their styles and keeps the worst overlap", () => {
    const tokens = [
      { content: "const", color: "red" },
      { content: " value", color: "green" },
      { content: " = 1", color: "blue" },
    ];
    const runs = lineRuns("const value = 1", tokens, [
      { start: 6, end: 11, severity: "warning" },
      { start: 8, end: 9, severity: "error" },
    ]);
    expect(runs.map((run) => [run.text, run.severity, run.token?.color])).toEqual([
      ["const", undefined, "red"],
      [" ", undefined, "green"],
      ["va", "warning", "green"],
      ["l", "error", "green"],
      ["ue", "warning", "green"],
      [" = 1", undefined, "blue"],
    ]);
  });

  it("underline plain lines when highlighting is unavailable", () => {
    const runs = lineRuns("abcdef", undefined, [{ start: 2, end: 4, severity: "information" }]);
    expect(runs.map((run) => [run.text, run.severity])).toEqual([
      ["ab", undefined],
      ["cd", "information"],
      ["ef", undefined],
    ]);
  });
});
