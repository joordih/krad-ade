import { describe, expect, it } from "vitest";
import type { CodeDiagnostic } from "../../protocol/CodeDiagnostic";
import { MINIMAP_MAX_COLUMNS, minimapFraction, minimapRows, minimapScrollTop, minimapWidth } from "./minimap";

function diagnostic(line: number, severity: CodeDiagnostic["severity"]): CodeDiagnostic {
  return {
    range: { start: { line, character: 0 }, end: { line, character: 1 } },
    severity,
    message: "problem",
    source: "rust-analyzer",
  };
}

describe("the code minimap", () => {
  it("scales line lengths and keeps the worst severity", () => {
    const rows = minimapRows(["const x = 1", "  ", "a".repeat(MINIMAP_MAX_COLUMNS + 20)], [
      diagnostic(0, "warning"),
      diagnostic(2, "error"),
    ]);
    expect(rows).toHaveLength(3);
    expect(rows[0]?.severity).toBe("warning");
    expect(rows[2]?.severity).toBe("error");
    expect(rows[2]?.width).toBe(1);
    expect(minimapWidth(rows[2]!)).toBe("100%");
  });

  it("buckets long files into the row budget", () => {
    const lines = Array.from({ length: 1000 }, (_, index) => "x".repeat(index % 40));
    const rows = minimapRows(lines, [], 25);
    expect(rows).toHaveLength(25);
    expect(rows[0]?.width).toBe(39 / MINIMAP_MAX_COLUMNS);
  });

  it("maps a pointer and a fraction onto the scroll range", () => {
    expect(minimapFraction(50, 0, 200)).toBe(0.25);
    expect(minimapFraction(-10, 0, 200)).toBe(0);
    expect(minimapFraction(250, 0, 200)).toBe(1);
    expect(minimapFraction(10, 0, 0)).toBe(0);
    expect(minimapScrollTop(0.5, 1000, 200)).toBe(400);
    expect(minimapScrollTop(2, 1000, 200)).toBe(800);
    expect(minimapScrollTop(0.5, 100, 200)).toBe(0);
  });
});
