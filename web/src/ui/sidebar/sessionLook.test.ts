import { describe, expect, it } from "vitest";
import { HUES, HUE_TOKENS, SESSION_ICONS, sessionGlyphClass, sessionHueClass, sessionIcon } from "./sessionLook";

describe("a session look", () => {
  it("maps every session icon to its Hugeicons name", () => {
    expect(SESSION_ICONS).toHaveLength(16);
    expect(sessionIcon(undefined)).toBe("layers-01");
    expect(sessionIcon("branch")).toBe("git-branch");
    expect(sessionIcon("spark")).toBe("ai-magic");
    expect(new Set(SESSION_ICONS.map(sessionIcon)).size).toBe(SESSION_ICONS.length);
  });

  it("maps every hue to a theme token instead of a colour literal", () => {
    expect(HUES).toHaveLength(9);
    for (const hue of HUES) expect(HUE_TOKENS[hue]).toMatch(/^--krad-/);
    expect(HUE_TOKENS.blue).toBe("--krad-web-hue-blue");
    expect(HUE_TOKENS.gray).toBe("--krad-text-muted");
  });

  it("marks the row glyph with the picked hue and falls back to the muted theme colour", () => {
    expect(sessionGlyphClass(undefined)).toBe("session-glyph");
    expect(sessionGlyphClass({ color: null, icon: "spark" })).toBe("session-glyph");
    expect(sessionGlyphClass({ color: "teal", icon: "spark" })).toBe("session-glyph hue-teal");
    expect(sessionHueClass("red")).toBe("hue-red");
    expect(sessionHueClass(undefined)).toBeUndefined();
  });
});
