import { describe, expect, it } from "vitest";
import {
  copyActionFor,
  copySelection,
  copyText,
  copyView,
  moveCopyCursor,
  startCopyMode,
  type CopyBounds,
} from "./terminalCopyMode";

const bounds: CopyBounds = { rows: 10, columns: 20, pageSize: 4 };

function key(key: string, extra: Partial<{ ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }> = {}) {
  return { key, ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...extra };
}

describe("terminal copy mode", () => {
  it("maps the keyboard to copy actions and ignores modified keys", () => {
    expect(copyActionFor(key("ArrowLeft"))).toBe("left");
    expect(copyActionFor(key("h"))).toBe("left");
    expect(copyActionFor(key("j"))).toBe("down");
    expect(copyActionFor(key("g"))).toBe("bufferStart");
    expect(copyActionFor(key("G"))).toBe("bufferEnd");
    expect(copyActionFor(key("y"))).toBe("copy");
    expect(copyActionFor(key("Enter"))).toBe("copy");
    expect(copyActionFor(key(" "))).toBe("anchor");
    expect(copyActionFor(key("Escape"))).toBe("exit");
    expect(copyActionFor(key("c", { ctrlKey: true }))).toBeUndefined();
  });

  it("moves and clamps the cursor over the whole buffer", () => {
    let mode = startCopyMode(0, 0);
    mode = moveCopyCursor(mode, "left", bounds);
    expect(mode.cursor).toEqual({ row: 0, column: 0 });
    mode = moveCopyCursor(mode, "down", bounds);
    expect(mode.cursor.row).toBe(1);
    mode = moveCopyCursor(mode, "lineEnd", bounds);
    expect(mode.cursor.column).toBe(19);
    mode = moveCopyCursor(mode, "pageDown", bounds);
    expect(mode.cursor.row).toBe(5);
    mode = moveCopyCursor(mode, "bufferEnd", bounds);
    expect(mode.cursor.row).toBe(9);
    mode = moveCopyCursor(mode, "down", bounds);
    expect(mode.cursor.row).toBe(9);
    mode = moveCopyCursor(mode, "bufferStart", bounds);
    expect(mode.cursor.row).toBe(0);
  });

  it("selects, anchors and copies lines by keyboard", () => {
    let mode = startCopyMode(1, 2);
    expect(copyText(mode, ["one", "two", "three"])).toBe("two");
    mode = moveCopyCursor(mode, "anchor", bounds);
    mode = moveCopyCursor(mode, "down", bounds);
    mode = moveCopyCursor(mode, "lineEnd", bounds);
    expect(copySelection(mode)).toEqual({ start: { row: 1, column: 2 }, end: { row: 2, column: 19 } });
    expect(copyText(mode, ["one", "abcdef", "ghijkl", "more"])).toBe("cdef\nghijkl");
    expect(copyView(mode, 2, 1, 10, 20).ranges).toEqual([
      { row: 0, start: 2, length: 18 },
      { row: 1, start: 0, length: 20 },
    ]);
    expect(copyView(mode, 2, 1, 10, 20).cursor).toEqual({ row: 1, column: 19 });
  });

  it("keeps only visible selection ranges", () => {
    let mode = startCopyMode(0, 0);
    mode = moveCopyCursor(mode, "anchor", bounds);
    mode = moveCopyCursor(mode, "down", bounds);
    mode = moveCopyCursor(mode, "down", bounds);
    expect(copyView(mode, 5, 5, 2, 20).ranges).toEqual([
      { row: 0, start: 0, length: 20 },
      { row: 1, start: 0, length: 20 },
    ]);
    expect(copyView(mode, 5, 5, 2, 20).cursor).toBeNull();
  });
});
