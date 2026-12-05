import { describe, expect, it } from "vitest";
import { readSidebarCollapsed, SIDEBAR_COLLAPSED_KEY, writeSidebarCollapsed } from "./shellPrefs";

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
