import { describe, expect, it } from "vitest";
import {
  clampSidebarWidth,
  DEFAULT_SIDEBAR_WIDTH,
  FOLDED_GROUPS_KEY,
  groupFoldKey,
  readFoldedGroups,
  readSidebarCollapsed,
  readSidebarWidth,
  SIDEBAR_COLLAPSED_KEY,
  SIDEBAR_WIDTH_KEY,
  toggleFold,
  writeFoldedGroups,
  writeSidebarCollapsed,
  writeSidebarWidth,
} from "./shellPrefs";

function storage(initial: Record<string, string> = {}) {
  const values = new Map(Object.entries(initial));
  return {
    values,
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => {
      values.set(key, value);
    },
  };
}

describe("sidebar preference", () => {
  it("defaults to expanded and restores a stored collapse", () => {
    expect(readSidebarCollapsed(storage())).toBe(false);
    expect(readSidebarCollapsed(storage({ [SIDEBAR_COLLAPSED_KEY]: "true" }))).toBe(true);
    expect(readSidebarCollapsed(storage({ [SIDEBAR_COLLAPSED_KEY]: "false" }))).toBe(false);
    expect(readSidebarCollapsed(storage({ [SIDEBAR_COLLAPSED_KEY]: "yes" }))).toBe(false);
  });

  it("writes both states and survives unavailable storage", () => {
    const store = storage();
    writeSidebarCollapsed(true, store);
    expect(store.values.get(SIDEBAR_COLLAPSED_KEY)).toBe("true");
    writeSidebarCollapsed(false, store);
    expect(store.values.get(SIDEBAR_COLLAPSED_KEY)).toBe("false");
    expect(readSidebarCollapsed({ getItem: () => { throw new Error("blocked"); } })).toBe(false);
    expect(() => writeSidebarCollapsed(true, { setItem: () => { throw new Error("full"); } })).not.toThrow();
  });
});

describe("sidebar width", () => {
  it("stays between the desktop's limits and leaves room for the session", () => {
    expect(clampSidebarWidth(100, 1440)).toBe(192);
    expect(clampSidebarWidth(900, 1440)).toBe(440);
    expect(clampSidebarWidth(400, 800)).toBe(348);
    expect(clampSidebarWidth(400, 500)).toBe(192);
    expect(clampSidebarWidth(Number.NaN, 1440)).toBe(DEFAULT_SIDEBAR_WIDTH);
  });

  it("restores the stored width and ignores a broken one", () => {
    const store = storage();
    expect(readSidebarWidth(1440, store)).toBe(DEFAULT_SIDEBAR_WIDTH);
    writeSidebarWidth(300, store);
    expect(readSidebarWidth(1440, store)).toBe(300);
    expect(readSidebarWidth(1440, storage({ [SIDEBAR_WIDTH_KEY]: "wide" }))).toBe(DEFAULT_SIDEBAR_WIDTH);
  });
});

describe("folded groups", () => {
  it("folds, unfolds and keeps groups of different environments apart", () => {
    const store = storage();
    const here = groupFoldKey("work", 1);
    writeFoldedGroups(toggleFold(new Set(), here), store);
    const folded = readFoldedGroups(store);
    expect(folded.has(here)).toBe(true);
    expect(folded.has(groupFoldKey("home", 1))).toBe(false);
    expect(toggleFold(folded, here).size).toBe(0);
  });

  it("starts unfolded when the stored value is not a list", () => {
    expect(readFoldedGroups(storage({ [FOLDED_GROUPS_KEY]: "{" })).size).toBe(0);
    expect(readFoldedGroups(storage({ [FOLDED_GROUPS_KEY]: "3" })).size).toBe(0);
  });
});
