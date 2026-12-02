import { describe, expect, it } from "vitest";
import type { CodeDiagnostic } from "../protocol/CodeDiagnostic";
import type { DiagnosticSeverity } from "../protocol/DiagnosticSeverity";
import { withFileDiagnostics, type FileDiagnosticMap } from "./files";
import {
  countSeverities,
  fileCounts,
  filterBySeverity,
  jumpFor,
  problemsByFile,
  scopeFiles,
  visibleProblems,
} from "./problems";

const ROOT = "/repo";

function diagnostic(line: number, character: number, severity: DiagnosticSeverity, message: string): CodeDiagnostic {
  return {
    range: { start: { line, character }, end: { line, character: character + 1 } },
    severity,
    message,
    source: "rust-analyzer",
  };
}

function sample(): FileDiagnosticMap {
  const files: { environment: string; path: string; diagnostics: CodeDiagnostic[] }[] = [
    {
      environment: "dev",
      path: "/repo/src/a.ts",
      diagnostics: [
        diagnostic(2, 4, "error", "boom"),
        diagnostic(0, 0, "information", "note"),
        diagnostic(2, 0, "warning", "careful"),
        diagnostic(6, 1, "hint", "idea"),
      ],
    },
    { environment: "dev", path: "/repo/src/b.rs", diagnostics: [diagnostic(1, 0, "warning", "unused")] },
    { environment: "dev", path: "/other/c.ts", diagnostics: [diagnostic(0, 0, "error", "outside the group")] },
    { environment: "stage", path: "/repo/src/a.ts", diagnostics: [diagnostic(3, 0, "error", "another environment")] },
    { environment: "dev", path: "/repo/src/empty.ts", diagnostics: [] },
  ];
  return files.reduce(withFileDiagnostics, {} as FileDiagnosticMap);
}

describe("the problems of a group", () => {
  it("collects one environment's diagnostics inside the group and leaves other environments and folders out", () => {
    const files = problemsByFile(sample(), "dev", ROOT);
    expect(files.map((file) => file.relative)).toEqual(["src/a.ts", "src/b.rs"]);
    expect(files.map((file) => file.name)).toEqual(["a.ts", "b.rs"]);
    expect(files[0]?.path).toBe("/repo/src/a.ts");
  });

  it("resolution one-based places, sorts deterministically and counts each severity", () => {
    const files = problemsByFile(sample(), "dev", ROOT);
    const first = files[0];
    expect(first?.problems.map((problem) => problem.message)).toEqual(["note", "careful", "boom", "idea"]);
    expect(first?.problems.map((problem) => `${problem.line}:${problem.column}`)).toEqual(["1:1", "3:1", "3:5", "7:2"]);
    expect(first?.counts).toEqual({ error: 1, warning: 1, information: 1, hint: 1, total: 4 });
    expect(fileCounts(files)).toEqual({ error: 1, warning: 2, information: 1, hint: 1, total: 5 });
  });

  it("keeps the last diagnostics for a file and forgets a file that reports none", () => {
    let diagnostics: FileDiagnosticMap = {};
    diagnostics = withFileDiagnostics(diagnostics, {
      environment: "dev",
      path: "/repo/src/a.ts",
      diagnostics: [diagnostic(0, 0, "error", "first")],
    });
    diagnostics = withFileDiagnostics(diagnostics, {
      environment: "dev",
      path: "/repo/src/a.ts",
      diagnostics: [diagnostic(1, 0, "warning", "second")],
    });
    expect(problemsByFile(diagnostics, "dev", ROOT)[0]?.problems.map((problem) => problem.message)).toEqual(["second"]);
    diagnostics = withFileDiagnostics(diagnostics, { environment: "dev", path: "/repo/src/a.ts", diagnostics: [] });
    expect(problemsByFile(diagnostics, "dev", ROOT)).toEqual([]);
  });

  it("filters by severity and scope without changing the kept files", () => {
    const files = problemsByFile(sample(), "dev", ROOT);
    expect(filterBySeverity(files, "warning").map((file) => file.relative)).toEqual(["src/a.ts", "src/b.rs"]);
    expect(filterBySeverity(files, "warning")[0]?.problems.map((problem) => problem.message)).toEqual(["careful"]);
    expect(filterBySeverity(files, "error").map((file) => file.relative)).toEqual(["src/a.ts"]);
    expect(filterBySeverity(files, "hint")[0]?.relative).toBe("src/a.ts");
    expect(filterBySeverity(files, "hint")[0]?.counts.total).toBe(1);
    expect(scopeFiles(files, "file", "/repo/src/b.rs").map((file) => file.relative)).toEqual(["src/b.rs"]);
    expect(scopeFiles(files, "file", undefined)).toEqual([]);
    expect(scopeFiles(files, "all", "/repo/src/b.rs").length).toBe(2);
    expect(visibleProblems(files, "warning", "file", "/repo/src/a.ts").map((file) => file.relative)).toEqual(["src/a.ts"]);
  });

  it("matches a jump only to the file it was aimed at", () => {
    const jump = { path: "/repo/src/a.ts", line: 2, nonce: 7 };
    expect(jumpFor(jump, "/repo/src/a.ts")).toBe(jump);
    expect(jumpFor(jump, "/repo/src/b.rs")).toBeUndefined();
    expect(jumpFor(undefined, "/repo/src/a.ts")).toBeUndefined();
  });

  it("counts an empty list as zero", () => {
    expect(countSeverities([])).toEqual({ error: 0, warning: 0, information: 0, hint: 0, total: 0 });
  });
});
