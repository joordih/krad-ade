import { describe, expect, it } from "vitest";
import {
  TOAST_PLACEMENT_KEY,
  clampPoint,
  clearStoredPlacement,
  defaultPoint,
  directionOf,
  placementOf,
  pointOf,
  readStoredPlacement,
  sideOf,
  snapPoint,
  toastOffsets,
  toastStackLayout,
  writeStoredPlacement,
  type ToastFrame,
} from "./toastPlacement";

const FRAME: ToastFrame = { width: 1000, height: 800, edge: 16, top: 64, sidebar: 200 };

function memoryStorage(initial: string | null = null) {
  let value = initial;
  return {
    getItem: (_key: string) => value,
    setItem: (_key: string, next: string) => {
      value = next;
    },
    removeItem: () => {
      value = null;
    },
  };
}

describe("toast anchors", () => {
  it("rests at the top right by default", () => {
    expect(defaultPoint(FRAME)).toEqual({ x: 984, y: 64 });
  });

  it("clamps anchors inside the edges and below the toolbar", () => {
    expect(clampPoint({ x: -20, y: 0 }, FRAME)).toEqual({ x: 16, y: 64 });
    expect(clampPoint({ x: 2000, y: 2000 }, FRAME)).toEqual({ x: 984, y: 784 });
  });

  it("travels between placement fractions and anchors", () => {
    expect(pointOf({ x: 0.5, y: 0.5 }, FRAME)).toEqual({ x: 500, y: 400 });
    expect(placementOf({ x: 500, y: 400 }, FRAME)).toEqual({ x: 0.5, y: 0.5 });
    expect(placementOf({ x: 123.456, y: 4 }, FRAME)).toEqual({ x: 0.1235, y: 0.005 });
  });

  it("takes its side and direction from the fractions", () => {
    expect(sideOf({ x: 0.49, y: 0.5 })).toBe("left");
    expect(sideOf({ x: 0.5, y: 0.5 })).toBe("right");
    expect(directionOf({ x: 0.5, y: 0.49 })).toBe("down");
    expect(directionOf({ x: 0.5, y: 0.5 })).toBe("up");
  });
});

describe("toast snapping", () => {
  it("snaps to the nearest edge or midline", () => {
    expect(snapPoint({ x: 980, y: 60 }, FRAME)).toEqual({
      point: { x: 984, y: 64 },
      guides: { x: true, y: true },
    });
    expect(snapPoint({ x: 210, y: 300 }, FRAME)).toEqual({
      point: { x: 216, y: 304 },
      guides: { x: true, y: false },
    });
  });

  it("rounds to the grid away from a guide", () => {
    expect(snapPoint({ x: 402, y: 300 }, FRAME)).toEqual({
      point: { x: 400, y: 304 },
      guides: { x: false, y: false },
    });
  });

  it("drops freely when snapping is off", () => {
    expect(snapPoint({ x: 402, y: 300 }, FRAME, false)).toEqual({
      point: { x: 400, y: 304 },
      guides: { x: false, y: false },
    });
  });

  it("clamps snapped anchors to the frame", () => {
    expect(snapPoint({ x: -50, y: -50 }, FRAME)).toEqual({
      point: { x: 16, y: 64 },
      guides: { x: true, y: true },
    });
  });
});

describe("toast stack layout", () => {
  it("mirrors the desktop column at every corner", () => {
    expect(toastStackLayout(null, FRAME)).toEqual({
      point: { x: 984, y: 64 },
      side: "right",
      direction: "down",
      alignItems: "flex-end",
      flexDirection: "column",
    });
    expect(toastStackLayout({ x: 0.06, y: 0.06 }, FRAME)).toEqual({
      point: { x: 60, y: 64 },
      side: "left",
      direction: "down",
      alignItems: "flex-start",
      flexDirection: "column",
    });
    expect(toastStackLayout({ x: 0.94, y: 0.94 }, FRAME)).toEqual({
      point: { x: 940, y: 752 },
      side: "right",
      direction: "up",
      alignItems: "flex-end",
      flexDirection: "column-reverse",
    });
  });

  it("turns the layout into insets from the anchored edges", () => {
    expect(toastOffsets(toastStackLayout(null, FRAME), FRAME)).toEqual({ right: 16, top: 64 });
    expect(toastOffsets(toastStackLayout({ x: 0.06, y: 0.06 }, FRAME), FRAME)).toEqual({ left: 60, top: 64 });
    expect(toastOffsets(toastStackLayout({ x: 0.94, y: 0.94 }, FRAME), FRAME)).toEqual({ right: 60, bottom: 48 });
  });
});

describe("stored toast placement", () => {
  it("round trips a browser placement", () => {
    const storage = memoryStorage();
    expect(readStoredPlacement(storage)).toBeNull();
    writeStoredPlacement({ x: 0.25, y: 0.75 }, storage);
    expect(readStoredPlacement(storage)).toEqual({ x: 0.25, y: 0.75 });
    clearStoredPlacement(storage);
    expect(readStoredPlacement(storage)).toBeNull();
  });

  it("keeps placements inside the window", () => {
    const storage = memoryStorage(JSON.stringify({ x: 1.4, y: -0.2 }));
    expect(readStoredPlacement(storage)).toEqual({ x: 1, y: 0 });
  });

  it("ignores malformed storage", () => {
    expect(readStoredPlacement(memoryStorage("{not json"))).toBeNull();
    expect(readStoredPlacement(memoryStorage(JSON.stringify({ x: "left", y: 0.5 })))).toBeNull();
    expect(readStoredPlacement(memoryStorage(JSON.stringify(null)))).toBeNull();
    expect(readStoredPlacement(memoryStorage(JSON.stringify({ x: 0.5, y: Number.NaN })))).toBeNull();
  });

  it("writes under the web placement key", () => {
    const storage = memoryStorage();
    writeStoredPlacement({ x: 0.1, y: 0.2 }, storage);
    expect(storage.getItem(TOAST_PLACEMENT_KEY)).toBe(JSON.stringify({ x: 0.1, y: 0.2 }));
  });
});
