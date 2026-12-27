import { describe, expect, it } from "vitest";
import { shellClass, VIEW_ENTRIES } from "./shellViews";

describe("shell views", () => {
  it("lists every view once in the desktop's order, with the web's own ones beside them", () => {
    expect(VIEW_ENTRIES.map((entry) => entry.view)).toEqual([
      "sessions",
      "notes",
      "review",
      "variants",
      "archive",
      "kraddies",
      "cloud",
      "health",
      "settings",
    ]);
  });

  it("separates the groups where the desktop does", () => {
    expect(VIEW_ENTRIES.filter((entry) => entry.separated).map((entry) => entry.view)).toEqual(["notes", "kraddies", "settings"]);
  });

  it("maps views to their shell classes", () => {
    expect(shellClass("sessions", true)).toBe("at-session");
    expect(shellClass("sessions", false)).toBe("at-list");
    expect(shellClass("review", true)).toBe("at-review");
    expect(shellClass("health", false)).toBe("at-health");
    expect(shellClass("archive", true)).toBe("at-archive");
    expect(shellClass("notes", true)).toBe("at-notes");
    expect(shellClass("cloud", true)).toBe("at-cloud");
    expect(shellClass("variants", true)).toBe("at-variants");
    expect(shellClass("kraddies", true)).toBe("at-kraddies");
    expect(shellClass("settings", true)).toBe("at-settings");
  });
});
