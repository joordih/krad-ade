import { describe, expect, it } from "vitest";
import { findMatches, noteShortcutOf, stepMatch } from "./noteFind";

const command = { altKey: false, ctrlKey: false, metaKey: true };

describe("note find", () => {
  it("finds every case-insensitive match and steps around the list", () => {
    expect(findMatches("Note note NOTE", "note")).toEqual([
      { start: 0, end: 4 },
      { start: 5, end: 9 },
      { start: 10, end: 14 },
    ]);
    expect(findMatches("abc", "  ")).toEqual([]);
    expect(stepMatch(2, 3, 1)).toBe(0);
    expect(stepMatch(0, 3, -1)).toBe(2);
    expect(stepMatch(0, 0, 1)).toBe(0);
  });

  it("maps editing shortcuts without hijacking Alt combinations", () => {
    expect(noteShortcutOf({ ...command, key: "b" })).toBe("bold");
    expect(noteShortcutOf({ ...command, key: "I" })).toBe("italic");
    expect(noteShortcutOf({ ...command, key: "k" })).toBe("link");
    expect(noteShortcutOf({ ...command, key: "e" })).toBe("code");
    expect(noteShortcutOf({ ...command, key: "s" })).toBe("save");
    expect(noteShortcutOf({ ...command, key: "f" })).toBe("find");
    expect(noteShortcutOf({ ...command, key: "b", altKey: true })).toBeUndefined();
    expect(noteShortcutOf({ altKey: false, ctrlKey: false, metaKey: false, key: "b" })).toBeUndefined();
  });
});
