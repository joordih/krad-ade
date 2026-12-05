import { describe, expect, it } from "vitest";
import {
  clampWidth,
  DEFAULT_PANEL_WIDTH,
  MAX_PANEL_WIDTH,
  MIN_PANEL_WIDTH,
  parseWidth,
  readWidth,
  resizedWidth,
  writeWidth,
} from "./panelWidth";

describe("side panel width", () => {
  it("keeps the width between the two limits", () => {
    expect(clampWidth(320)).toBe(320);
    expect(clampWidth(100)).toBe(MIN_PANEL_WIDTH);
    expect(clampWidth(9999)).toBe(MAX_PANEL_WIDTH);
    expect(clampWidth(Number.NaN)).toBe(DEFAULT_PANEL_WIDTH);
  });

  it("reads back the width kept for the browser", () => {
    const kept = new Map<string, string>();
    const storage = {
      getItem: (key: string) => kept.get(key) ?? null,
      setItem: (key: string, value: string) => kept.set(key, value),
    };
    expect(readWidth(storage)).toBe(DEFAULT_PANEL_WIDTH);
    writeWidth(storage, 420);
    expect(readWidth(storage)).toBe(420);
    expect(parseWidth("nope")).toBe(DEFAULT_PANEL_WIDTH);
  });

  it("adds the dragged distance", () => {
    expect(resizedWidth(300, 40)).toBe(340);
    expect(resizedWidth(300, -200)).toBe(MIN_PANEL_WIDTH);
  });
});
