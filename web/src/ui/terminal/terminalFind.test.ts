import { describe, expect, it } from "vitest";
import {
  findLineMatches,
  findMatches,
  highlightRanges,
  isRegexValid,
  matchAtColumn,
  nextMatchIndex,
  scrollForRow,
  searchStatus,
  viewportRow,
} from "./terminalFind";

describe("terminal search", () => {
  it("finds every occurrence on a line, respecting case", () => {
    expect(findLineMatches("Error error ERROR", "error", false)).toEqual([
      { column: 0, length: 5 },
      { column: 6, length: 5 },
      { column: 12, length: 5 },
    ]);
    expect(findLineMatches("Error error ERROR", "error", true)).toEqual([{ column: 6, length: 5 }]);
    expect(findLineMatches("aaaa", "aa", false)).toEqual([
      { column: 0, length: 2 },
      { column: 2, length: 2 },
    ]);
    expect(findLineMatches("anything", "", false)).toEqual([]);
  });

  it("finds regular-expression matches and reports invalid patterns", () => {
    expect(findLineMatches("error 42 and error 7", "error \\d+", false, true)).toEqual([
      { column: 0, length: 8 },
      { column: 13, length: 7 },
    ]);
    expect(findLineMatches("Error ERROR", "ERROR", true, true)).toEqual([{ column: 6, length: 5 }]);
    expect(findLineMatches("Error ERROR", "error", false, true)).toEqual([
      { column: 0, length: 5 },
      { column: 6, length: 5 },
    ]);
    expect(findLineMatches("a1 b22", "\\w\\d+", false, true)).toEqual([
      { column: 0, length: 2 },
      { column: 3, length: 3 },
    ]);
    expect(findLineMatches("anything", "[", false, true)).toEqual([]);
    expect(isRegexValid("[")).toBe(false);
    expect(isRegexValid("a+")).toBe(true);
    expect(searchStatus(0, 0, true, true)).toBe("Invalid regex");
  });

  it("numbers matches by buffer row", () => {
    expect(findMatches(["one", "two one", "nope"], "one", false)).toEqual([
      { row: 0, column: 0, length: 3 },
      { row: 1, column: 4, length: 3 },
    ]);
    expect(matchAtColumn(findMatches(["one"], "one", false), 0, 1)).toEqual({ row: 0, column: 0, length: 3 });
    expect(matchAtColumn(findMatches(["one"], "one", false), 0, 9)).toBeUndefined();
  });

  it("wraps older and newer navigation", () => {
    expect(nextMatchIndex(0, 3, -1)).toBe(2);
    expect(nextMatchIndex(2, 3, 1)).toBe(0);
    expect(nextMatchIndex(0, 0, 1)).toBe(0);
  });

  it("shows the desktop status text", () => {
    expect(searchStatus(0, 0, false)).toBe("Type to search");
    expect(searchStatus(0, 0, true)).toBe("No matches");
    expect(searchStatus(2, 12, true)).toBe("3 / 12");
    expect(searchStatus(30, 12, true)).toBe("12 / 12");
  });

  it("keeps only the matches on screen and marks the active one", () => {
    const matches = findMatches(["one", "two one", "three", "one four"], "one", false);
    expect(highlightRanges(matches, 1, 10, 10, 3)).toEqual([
      { row: 0, column: 0, length: 3, active: false },
      { row: 1, column: 4, length: 3, active: true },
    ]);
    expect(highlightRanges(matches, 1, 10, 8, 4)).toEqual([{ row: 1, column: 0, length: 3, active: false }]);
    expect(highlightRanges(matches, 1, 10, 2, 3)).toEqual([]);
  });

  it("scrolls a match near the middle and maps it into the viewport", () => {
    const scrollback = 100;
    const rows = 10;
    const viewportY = scrollForRow(50, scrollback, rows);
    expect(viewportY).toBe(55);
    expect(viewportRow(50, scrollback, viewportY)).toBe(5);
    expect(scrollForRow(10, scrollback, rows)).toBe(95);
    expect(viewportRow(10, scrollback, 95)).toBe(5);
    expect(scrollForRow(0, 0, rows)).toBe(0);
    expect(viewportRow(0, 0, 0)).toBe(0);
  });
});
