import { describe, expect, it } from "vitest";
import type { DirEntry } from "../../protocol/DirEntry";
import { freeName, pasteDestination, pastePlan, takenCandidates, type FileClipboard } from "./clipboard";

function entry(path: string, kind: DirEntry["kind"] = "file"): DirEntry {
  return { name: path.slice(path.lastIndexOf("/") + 1), path, kind };
}

describe("the file clipboard", () => {
  it("moves cut entries into the target and skips no-ops", () => {
    const clipboard: FileClipboard = {
      mode: "cut",
      entries: [entry("/r/a.ts"), entry("/r/src", "directory"), entry("/r/old/b.ts"), entry("/r/src/inner.ts")],
    };
    const plan = pastePlan(clipboard, "/r/src");
    expect(plan.moves.map((item) => item.path)).toEqual(["/r/a.ts", "/r/old/b.ts"]);
    expect(plan.unchanged).toBe(1);
    expect(plan.invalid).toBe(1);
    expect(plan.copies).toEqual([]);
  });

  it("copies files but never folders or descendants into themselves", () => {
    const clipboard: FileClipboard = {
      mode: "copy",
      entries: [entry("/r/a.ts"), entry("/r/b.ts"), entry("/r/src", "directory")],
    };
    const plan = pastePlan(clipboard, "/r/sub");
    expect(plan.copies.map((item) => item.path)).toEqual(["/r/a.ts", "/r/b.ts"]);
    expect(plan.folders).toBe(1);
    expect(plan.moves).toEqual([]);
    expect(plan.invalid).toBe(0);

    const self: FileClipboard = { mode: "copy", entries: [entry("/r/src", "directory")] };
    expect(pastePlan(self, "/r/src/deep").folders).toBe(1);
  });

  it("pastes into a single selected folder and otherwise into the root", () => {
    expect(pasteDestination([entry("/r/src", "directory")], "/r")).toBe("/r/src");
    expect(pasteDestination([entry("/r/a.ts")], "/r")).toBe("/r");
    expect(pasteDestination([entry("/r/a.ts"), entry("/r/src", "directory")], "/r")).toBe("/r");
    expect(pasteDestination([], "/r")).toBe("/r");
  });

  it("finds a free name beside existing copies", () => {
    expect(takenCandidates("a.ts", 2)).toEqual(["a.ts", "a copy.ts", "a copy 2.ts"]);
    expect(takenCandidates("LICENSE", 1)).toEqual(["LICENSE", "LICENSE copy"]);
    expect(freeName("a.ts", new Set())).toBe("a.ts");
    expect(freeName("a.ts", new Set(["a.ts"]))).toBe("a copy.ts");
    expect(freeName("a.ts", new Set(["A.TS", "a copy.ts"]))).toBe("a copy 2.ts");
    expect(freeName(".env", new Set([".env"]))).toBe(".env copy");
  });
});
