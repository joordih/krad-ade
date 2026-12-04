import { describe, expect, it } from "vitest";
import { placePopover, type AnchorRect, type MenuSize, type Viewport } from "./menuPlacement";

const VIEWPORT: Viewport = { width: 1280, height: 800 };
const MENU: MenuSize = { width: 300, height: 240 };
const GAP = 8;
const MARGIN = 24;

function anchor(over: Partial<AnchorRect> = {}): AnchorRect {
  return { top: 200, left: 200, width: 34, height: 34, ...over };
}

describe("placePopover", () => {
  it("opens below an end-aligned control inside the sidebar", () => {
    const spot = placePopover(anchor({ top: 120, left: 500, width: 34 }), MENU, VIEWPORT, "below-end", GAP, MARGIN);
    expect(spot.top).toBe(120 + 34 + GAP);
    expect(spot.left).toBe(500 + 34 - MENU.width);
    expect(spot.maxHeight).toBe(MENU.height);
  });

  it("keeps a below-end menu on screen at the left edge of the sidebar", () => {
    const trigger = anchor({ top: 120, left: 246, width: 34 });
    expect(trigger.left + trigger.width - MENU.width).toBeLessThan(MARGIN);
    const spot = placePopover(trigger, MENU, VIEWPORT, "below-end", GAP, MARGIN);
    expect(spot.left).toBe(MARGIN);
    expect(spot.left).toBeGreaterThanOrEqual(0);
    expect(spot.top).toBe(120 + 34 + GAP);
  });

  it("clamps below-end horizontally at the right edge", () => {
    const spot = placePopover(anchor({ top: 120, left: 1240, width: 34 }), MENU, VIEWPORT, "below-end", GAP, MARGIN);
    expect(spot.left).toBe(VIEWPORT.width - MENU.width - MARGIN);
    expect(spot.left + MENU.width).toBeLessThanOrEqual(VIEWPORT.width);
  });

  it("opens above a start-aligned control above the composer", () => {
    const spot = placePopover(anchor({ top: 600, left: 400, width: 120 }), MENU, VIEWPORT, "above-start", GAP, MARGIN);
    expect(spot.top).toBe(600 - GAP - MENU.height);
    expect(spot.left).toBe(400);
    expect(spot.maxHeight).toBe(MENU.height);
  });

  it("clamps an above-end menu near the right edge", () => {
    const spot = placePopover(anchor({ top: 600, left: 1240, width: 34 }), MENU, VIEWPORT, "above-end", GAP, MARGIN);
    expect(spot.left).toBe(VIEWPORT.width - MENU.width - MARGIN);
    expect(spot.top).toBe(600 - GAP - MENU.height);
  });

  it("flips a below menu above when the footer leaves no room", () => {
    const spot = placePopover(anchor({ top: 700, left: 400, width: 34, height: 34 }), MENU, VIEWPORT, "below-end", GAP, MARGIN);
    expect(spot.top).toBe(700 - GAP - MENU.height);
    expect(spot.top).toBeGreaterThanOrEqual(MARGIN);
  });

  it("flips an above menu below when the header leaves no room", () => {
    const spot = placePopover(anchor({ top: 40, left: 400, width: 34, height: 34 }), MENU, VIEWPORT, "above-start", GAP, MARGIN);
    expect(spot.top).toBe(40 + 34 + GAP);
    expect(spot.top + MENU.height).toBeLessThanOrEqual(VIEWPORT.height);
  });

  it("never overflows the top or bottom when the menu is taller than the viewport", () => {
    const tall: MenuSize = { width: 300, height: 900 };
    const spot = placePopover(anchor({ top: 100, left: 400, width: 34, height: 34 }), tall, VIEWPORT, "below-start", GAP, MARGIN);
    expect(spot.top).toBe(MARGIN);
    expect(spot.top + spot.maxHeight).toBeLessThanOrEqual(VIEWPORT.height - MARGIN);
    expect(spot.maxHeight).toBe(VIEWPORT.height - MARGIN * 2);
  });

  it("keeps the menu fully inside the viewport on every side near the bottom-left corner", () => {
    const spot = placePopover(
      anchor({ top: 760, left: 0, width: 34, height: 34 }),
      MENU,
      VIEWPORT,
      "below-end",
      GAP,
      MARGIN,
    );
    expect(spot.left).toBe(MARGIN);
    expect(spot.top).toBeGreaterThanOrEqual(MARGIN);
    expect(spot.top + spot.maxHeight).toBeLessThanOrEqual(VIEWPORT.height - MARGIN);
  });

  it("drops a tab menu under the tab strip and clamps it to the right edge", () => {
    const tabs: AnchorRect = { top: 0, left: 1000, width: 260, height: 36 };
    const spot = placePopover(tabs, MENU, VIEWPORT, "under-tabs", GAP, MARGIN);
    expect(spot.top).toBe(36 + GAP);
    expect(spot.left).toBe(VIEWPORT.width - MENU.width - MARGIN);
  });
});
