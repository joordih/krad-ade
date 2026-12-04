import { describe, expect, it } from "vitest";
import type { DirEntry } from "../../protocol/DirEntry";
import { clickSelection, clearMissing, EMPTY_SELECTION, selectAll, selectedPaths } from "./selection";

function entry(path: string, kind: DirEntry["kind"] = "file"): DirEntry {
  return { name: path.slice(path.lastIndexOf("/") + 1), path, kind };
}

describe("file selection", () => {
  it("replaces, toggles and ranges over the visible rows", () => {
    const rows = [entry("/r/a.ts"), entry("/r/b.ts"), entry("/r/c.ts"), entry("/r/d.ts")];
    const only = clickSelection(EMPTY_SELECTION, rows[1]!, "only", rows);
    expect(selectedPaths(only)).toEqual(["/r/b.ts"]);
    expect(only.anchor).toBe("/r/b.ts");

    const toggled = clickSelection(only, rows[2]!, "toggle", rows);
    expect(selectedPaths(toggled)).toEqual(["/r/b.ts", "/r/c.ts"]);
    expect(selectedPaths(clickSelection(toggled, rows[1]!, "toggle", rows))).toEqual(["/r/c.ts"]);

    const forward = clickSelection(only, rows[3]!, "range", rows);
    expect(selectedPaths(forward)).toEqual(["/r/b.ts", "/r/c.ts", "/r/d.ts"]);
    expect(forward.anchor).toBe("/r/b.ts");

    const backward = clickSelection(forward, rows[0]!, "range", rows);
    expect(selectedPaths(backward)).toEqual(["/r/a.ts", "/r/b.ts"]);
    expect(backward.anchor).toBe("/r/b.ts");
  });

  it("falls back to the clicked row when the anchor is hidden", () => {
    const rows = [entry("/r/a.ts"), entry("/r/b.ts")];
    const stale = { entries: [entry("/r/hidden.ts")], anchor: "/r/hidden.ts" };
    const next = clickSelection(stale, rows[1]!, "range", rows);
    expect(selectedPaths(next)).toEqual(["/r/b.ts"]);
    expect(next.anchor).toBe("/r/b.ts");
  });

  it("selects every visible entry and drops rows that disappeared", () => {
    const rows = [entry("/r/a.ts"), entry("/r/src", "directory")];
    const all = selectAll(rows);
    expect(selectedPaths(all)).toEqual(["/r/a.ts", "/r/src"]);
    expect(all.anchor).toBe("/r/a.ts");
    expect(selectedPaths(clearMissing(all, [rows[1]!]))).toEqual(["/r/src"]);
    expect(clearMissing(all, rows)).toBe(all);
  });
});
