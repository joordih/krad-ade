import { describe, expect, it } from "vitest";
import {
  applyTextZoom,
  clampTextZoom,
  largerTextZoom,
  parseTextZoom,
  readTextZoom,
  resetTextZoom,
  smallerTextZoom,
  TEXT_ZOOM_DEFAULT,
  TEXT_ZOOM_KEY,
  TEXT_ZOOM_MAX,
  TEXT_ZOOM_MIN,
  TEXT_ZOOM_PROPERTY,
  TEXT_ZOOM_STEP,
  writeTextZoom,
} from "./textZoom";

function memory() {
  const kept = new Map<string, string>();
  return {
    getItem: (name: string) => kept.get(name) ?? null,
    setItem: (name: string, value: string) => void kept.set(name, value),
  };
}

function root() {
  const properties = new Map<string, string>();
  return {
    style: {
      setProperty: (name: string, value: string) => void properties.set(name, value),
    },
    properties,
  };
}

describe("text zoom", () => {
  it("starts at the actual size and stays inside the bounds", () => {
    expect(TEXT_ZOOM_DEFAULT).toBe(1);
    expect(TEXT_ZOOM_MIN).toBeLessThan(TEXT_ZOOM_DEFAULT);
    expect(TEXT_ZOOM_MAX).toBeGreaterThan(TEXT_ZOOM_DEFAULT);
    expect(clampTextZoom(TEXT_ZOOM_MIN - 1)).toBe(TEXT_ZOOM_MIN);
    expect(clampTextZoom(TEXT_ZOOM_MAX + 1)).toBe(TEXT_ZOOM_MAX);
    expect(clampTextZoom(Number.NaN)).toBe(TEXT_ZOOM_DEFAULT);
    expect(clampTextZoom(Number.POSITIVE_INFINITY)).toBe(TEXT_ZOOM_DEFAULT);
  });

  it("rounds to one decimal place", () => {
    expect(clampTextZoom(1.04)).toBe(1);
    expect(clampTextZoom(1.06)).toBe(1.1);
    expect(clampTextZoom(1.94)).toBe(1.6);
  });

  it("steps larger and smaller and resets to the default", () => {
    expect(largerTextZoom(1)).toBe(1.1);
    expect(largerTextZoom(TEXT_ZOOM_MAX)).toBe(TEXT_ZOOM_MAX);
    expect(smallerTextZoom(1)).toBe(0.9);
    expect(smallerTextZoom(TEXT_ZOOM_MIN)).toBe(TEXT_ZOOM_MIN);
    expect(largerTextZoom(1.1)).toBe(1.2);
    expect(smallerTextZoom(1.1)).toBe(1);
    expect(resetTextZoom()).toBe(TEXT_ZOOM_DEFAULT);
    expect(TEXT_ZOOM_STEP).toBe(0.1);
  });

  it("parses stored values and falls back cleanly", () => {
    expect(parseTextZoom(null)).toBe(TEXT_ZOOM_DEFAULT);
    expect(parseTextZoom("")).toBe(TEXT_ZOOM_DEFAULT);
    expect(parseTextZoom("   ")).toBe(TEXT_ZOOM_DEFAULT);
    expect(parseTextZoom("1.25")).toBe(1.3);
    expect(parseTextZoom("nope")).toBe(TEXT_ZOOM_DEFAULT);
    expect(parseTextZoom("5")).toBe(TEXT_ZOOM_MAX);
    expect(parseTextZoom("0.1")).toBe(TEXT_ZOOM_MIN);
  });

  it("reads and writes through storage", () => {
    const storage = memory();
    expect(readTextZoom(storage)).toBe(TEXT_ZOOM_DEFAULT);
    writeTextZoom(storage, 1.3);
    expect(storage.getItem(TEXT_ZOOM_KEY)).toBe("1.3");
    expect(readTextZoom(storage)).toBe(1.3);
    writeTextZoom(storage, 9);
    expect(storage.getItem(TEXT_ZOOM_KEY)).toBe(String(TEXT_ZOOM_MAX));
    expect(readTextZoom({ getItem: () => { throw new Error("blocked"); }, setItem: () => undefined })).toBe(TEXT_ZOOM_DEFAULT);
    expect(() => writeTextZoom({ getItem: () => null, setItem: () => { throw new Error("blocked"); } }, 1.1)).not.toThrow();
  });

  it("applies the scale to the document root", () => {
    const documentRoot = root();
    applyTextZoom(documentRoot, 1.2);
    expect(documentRoot.properties.get(TEXT_ZOOM_PROPERTY)).toBe("1.2");
    applyTextZoom(documentRoot, 10);
    expect(documentRoot.properties.get(TEXT_ZOOM_PROPERTY)).toBe(String(TEXT_ZOOM_MAX));
    applyTextZoom(documentRoot, Number.NaN);
    expect(documentRoot.properties.get(TEXT_ZOOM_PROPERTY)).toBe(String(TEXT_ZOOM_DEFAULT));
  });
});
