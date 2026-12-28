import { describe, expect, it } from "vitest";
import type { FileEdit } from "../../../protocol/FileEdit";
import type { ToolCall } from "../../../protocol/ToolCall";
import { editCounts, hasToolDetails, lineNumber, numberedLines, shownEditLines, signOf, toolFailed } from "./diffs";

const edit: FileEdit = {
  path: "/r/src/main.rs",
  lines: [
    { change: "Kept", text: "fn main() {", old_line: 1, new_line: 1 },
    { change: "Removed", text: "    old();", old_line: 2 },
    { change: "Added", text: "    new();", new_line: 2 },
    { change: "Gap", text: "" },
    { change: "Added", text: "}", new_line: 8 },
  ],
};

function call(change: Partial<ToolCall> = {}): ToolCall {
  return { name: "Edit", kind: "Edit", summary: "main.rs", ...change };
}

describe("edit diffs", () => {
  it("counts the added and removed lines of every edit", () => {
    expect(editCounts([edit])).toEqual({ added: 2, removed: 1 });
    expect(editCounts([edit, { path: "/r/a.rs", lines: [{ change: "Kept", text: "a" }] }])).toEqual({ added: 2, removed: 1 });
    expect(editCounts([])).toEqual({ added: 0, removed: 0 });
    expect(editCounts(undefined)).toEqual({ added: 0, removed: 0 });
  });

  it("cuts long diffs and hides the rest", () => {
    const lines = Array.from({ length: 30 }, (_, at): FileEdit["lines"][number] => ({ change: "Kept", text: String(at) }));
    expect(shownEditLines(lines).lines).toHaveLength(24);
    expect(shownEditLines(lines).hidden).toBe(6);
    expect(shownEditLines(lines.slice(0, 3)).hidden).toBe(0);
    expect(shownEditLines(lines, 2).lines.map((line) => line.text)).toEqual(["0", "1"]);
  });

  it("numbers edited lines by their new line and kept lines by their old one", () => {
    const [kept, removed, added] = edit.lines;
    expect(lineNumber(kept!)).toBe(1);
    expect(lineNumber(removed!)).toBe(2);
    expect(lineNumber(added!)).toBe(2);
    expect(lineNumber({ change: "Gap", text: "" })).toBeNull();
    expect(numberedLines(edit.lines)).toBe(true);
    expect(numberedLines([{ change: "Added", text: "a" }])).toBe(false);
  });

  it("marks added and removed lines with their sign", () => {
    expect(signOf({ change: "Added", text: "a" })).toBe("+");
    expect(signOf({ change: "Removed", text: "a" })).toBe("-");
    expect(signOf({ change: "Kept", text: "a" })).toBe("");
    expect(signOf({ change: "Gap", text: "" })).toBe("");
  });

  it("opens details only for edits or outputs, and reports failures", () => {
    expect(hasToolDetails(call(), undefined)).toBe(false);
    expect(hasToolDetails(call({ edits: [edit] }), undefined)).toBe(true);
    expect(hasToolDetails(call(), { text: "", failure: null })).toBe(true);
    expect(toolFailed({ text: "boom", failure: "exit 1" })).toBe("exit 1");
    expect(toolFailed({ text: "ok", failure: null })).toBeNull();
    expect(toolFailed(undefined)).toBeNull();
  });
});
