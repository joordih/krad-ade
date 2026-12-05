import { describe, expect, it } from "vitest";
import {
  CLEAR_SEQUENCE,
  clampTerminalFont,
  copiedSelection,
  DEFAULT_TERMINAL_FONT,
  INTERRUPT_SEQUENCE,
  isTerminalSearchShortcut,
  MAX_TERMINAL_FONT,
  MIN_TERMINAL_FONT,
  readTerminalFont,
  TERMINAL_FONT_KEY,
  terminalFontPercent,
  writeTerminalFont,
  zoomTerminalFont,
} from "./terminalActions";

function storage(initial: Record<string, string> = {}) {
  const values = new Map(Object.entries(initial));
  return {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => {
      values.set(key, value);
    },
  };
}

function key(overrides: Partial<{ key: string; metaKey: boolean; ctrlKey: boolean; altKey: boolean }>) {
  return { key: "f", metaKey: false, ctrlKey: false, altKey: false, ...overrides };
}

describe("terminal actions", () => {
  it("clamps and zooms the font", () => {
    expect(clampTerminalFont(2)).toBe(MIN_TERMINAL_FONT);
    expect(clampTerminalFont(90)).toBe(MAX_TERMINAL_FONT);
    expect(clampTerminalFont(Number.NaN)).toBe(DEFAULT_TERMINAL_FONT);
    expect(zoomTerminalFont(12, 1)).toBe(13);
    expect(zoomTerminalFont(MAX_TERMINAL_FONT, 1)).toBe(MAX_TERMINAL_FONT);
  });

  it("remembers the font per browser", () => {
    const store = storage();
    expect(readTerminalFont(store)).toBeUndefined();
    writeTerminalFont(store, 16.4);
    expect(store.getItem(TERMINAL_FONT_KEY)).toBe("16");
    expect(readTerminalFont(store)).toBe(16);
    expect(readTerminalFont(storage({ [TERMINAL_FONT_KEY]: "nope" }))).toBeUndefined();
  });

  it("reports the zoom percentage", () => {
    expect(terminalFontPercent(13, 13)).toBe(100);
    expect(terminalFontPercent(26, 13)).toBe(200);
    expect(terminalFontPercent(10, 13)).toBe(77);
  });

  it("uses ctrl or meta with f for search", () => {
    expect(isTerminalSearchShortcut(key({ metaKey: true }))).toBe(true);
    expect(isTerminalSearchShortcut(key({ ctrlKey: true }))).toBe(true);
    expect(isTerminalSearchShortcut(key({ key: "F", ctrlKey: true }))).toBe(true);
    expect(isTerminalSearchShortcut(key({}))).toBe(false);
    expect(isTerminalSearchShortcut(key({ ctrlKey: true, altKey: true }))).toBe(false);
    expect(isTerminalSearchShortcut(key({ key: "g", ctrlKey: true }))).toBe(false);
  });

  it("sends the desktop clear and interrupt sequences", () => {
    expect(CLEAR_SEQUENCE).toBe("\u000c");
    expect(INTERRUPT_SEQUENCE).toBe("\u0003");
  });

  it("trims copied selections", () => {
    expect(copiedSelection("  hello\nworld \n")).toBe("hello\nworld");
  });
});
