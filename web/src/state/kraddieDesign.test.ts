import { describe, expect, it } from "vitest";
import {
  addDesignColor,
  animateMood,
  BODY_STYLES,
  defaultDesign,
  MAX_PALETTE_COLORS,
  recolorDesign,
  removeDesignColor,
  restyleDesign,
  toggleDesignLayer,
} from "./kraddies";

describe("kraddie design", () => {
  it("offers the four desktop bodies", () => {
    expect(BODY_STYLES.map((style) => style.id)).toEqual(["kraken", "blob", "bot", "ghost"]);
    expect(restyleDesign(defaultDesign(), "ghost").style).toBe("ghost");
    expect(animateMood(defaultDesign(), "working", "bounce").moods.working.animation).toBe("bounce");
    expect(toggleDesignLayer(defaultDesign(), 0, false).layers[0]?.shown).toBe("off");
    expect(toggleDesignLayer(defaultDesign(), 9, false).layers[0]?.shown).toBe("on");
  });

  it("recolors and resizes the palette without dropping the face", () => {
    const design = defaultDesign();
    const recolored = recolorDesign(design, 1, "#123456");
    expect(recolored.palette[1]).toBe("#123456");
    expect(recolored.layers).toBe(design.layers);
    expect(recolorDesign(design, 99, "#123456")).toBe(design);
    expect(addDesignColor(design).palette).toHaveLength(design.palette.length + 1);
    expect(removeDesignColor(design, 0).palette).toHaveLength(design.palette.length - 1);
    expect(removeDesignColor({ ...design, palette: ["#123456"] }, 0).palette).toEqual(["#123456"]);
    expect(addDesignColor({ ...design, palette: Array(MAX_PALETTE_COLORS).fill("#123456") })).toBeDefined();
  });
});
