import { describe, expect, it } from "vitest";
import { SHELL_SECTIONS, shellClass, shellLabel } from "./shellViews";

describe("shell views", () => {
  it("labels every view", () => {
    expect(shellLabel("sessions")).toBe("Sessions");
    expect(shellLabel("review")).toBe("Review");
    expect(shellLabel("archive")).toBe("Archive");
    expect(shellLabel("notes")).toBe("Notes");
    expect(shellLabel("health")).toBe("Harness health");
    expect(shellLabel("cloud")).toBe("Cloud");
    expect(shellLabel("variants")).toBe("Variants");
    expect(shellLabel("kraddies")).toBe("Kraddies");
    expect(shellLabel("settings")).toBe("Settings");
  });

  it("gives every section an icon and open/close titles", () => {
    for (const section of SHELL_SECTIONS) {
      expect(section.icon.length).toBeGreaterThan(0);
      expect(section.open.length).toBeGreaterThan(0);
      expect(section.close.length).toBeGreaterThan(0);
    }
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
