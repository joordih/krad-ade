import { describe, expect, it } from "vitest";
import {
  HUE_TOKENS,
  isDarkAppearance,
  shellAlpha,
  tintAdjustable,
  tintAlpha,
  windowSurface,
} from "./windowMaterial";

describe("window material", () => {
  it("settles appearance against the system preference", () => {
    expect(isDarkAppearance("Dark", false)).toBe(true);
    expect(isDarkAppearance("Light", true)).toBe(false);
    expect(isDarkAppearance("System", true)).toBe(true);
    expect(isDarkAppearance("System", false)).toBe(false);
  });

  it("maps the desktop shell opacity for every material", () => {
    expect(shellAlpha("Opaque", false)).toBe(1);
    expect(shellAlpha("Opaque", true)).toBe(1);
    expect(shellAlpha("Blurred", false)).toBe(0.85);
    expect(shellAlpha("Blurred", true)).toBe(0.85);
    expect(shellAlpha("Mica", false)).toBe(0.8);
    expect(shellAlpha("Mica", true)).toBe(0);
    expect(shellAlpha("Glass", false)).toBe(0.8);
    expect(shellAlpha("Glass", true)).toBe(0.65);
  });

  it("adjusts the tint only on blurred and glass windows", () => {
    expect(tintAdjustable("Opaque")).toBe(false);
    expect(tintAdjustable("Mica")).toBe(false);
    expect(tintAdjustable("Blurred")).toBe(true);
    expect(tintAdjustable("Glass")).toBe(true);
  });

  it("turns tint opacity into a fraction", () => {
    expect(tintAlpha(null)).toBeNull();
    expect(tintAlpha(undefined)).toBeNull();
    expect(tintAlpha(Number.NaN)).toBeNull();
    expect(tintAlpha(0)).toBe(0);
    expect(tintAlpha(45)).toBe(0.45);
    expect(tintAlpha(140)).toBe(1);
    expect(tintAlpha(-20)).toBe(0);
  });
});

describe("window surface", () => {
  it("names the material class from the protocol value", () => {
    expect(windowSurface("Opaque", null, "Light", false).materialClass).toBe("backdrop-material-opaque");
    expect(windowSurface("Blurred", null, "Light", false).materialClass).toBe("backdrop-material-blurred");
    expect(windowSurface("Mica", null, "Light", false).materialClass).toBe("backdrop-material-mica");
    expect(windowSurface("Glass", null, "Light", false).materialClass).toBe("backdrop-material-glass");
  });

  it("applies a tint hue and opacity to blurred and glass surfaces", () => {
    expect(windowSurface("Blurred", { hue: "teal", opacity: 40 }, "Dark", false)).toEqual({
      materialClass: "backdrop-material-blurred",
      alpha: 0.4,
      hue: "teal",
      hueToken: "var(--krad-web-hue-teal)",
    });
    expect(windowSurface("Glass", { hue: "yellow" }, "Light", false)).toEqual({
      materialClass: "backdrop-material-glass",
      alpha: 0.8,
      hue: "yellow",
      hueToken: "var(--krad-web-hue-yellow)",
    });
  });

  it("ignores tint on opaque and mica windows", () => {
    expect(windowSurface("Opaque", { hue: "red", opacity: 30 }, "Dark", false)).toEqual({
      materialClass: "backdrop-material-opaque",
      alpha: 1,
      hue: null,
      hueToken: null,
    });
    expect(windowSurface("Mica", { hue: "blue", opacity: 30 }, "Light", false)).toEqual({
      materialClass: "backdrop-material-mica",
      alpha: 0.8,
      hue: null,
      hueToken: null,
    });
  });

  it("uses the system preference for system appearance", () => {
    expect(windowSurface("Glass", null, "System", true).alpha).toBe(0.65);
    expect(windowSurface("Glass", null, "System", false).alpha).toBe(0.8);
    expect(windowSurface("Mica", null, "System", true).alpha).toBe(0);
  });

  it("gives every hue a token", () => {
    for (const token of Object.values(HUE_TOKENS)) expect(token.startsWith("var(--krad-")).toBe(true);
  });
});
