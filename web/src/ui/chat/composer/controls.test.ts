import { describe, expect, it } from "vitest";
import { effortLabel, effortTrigger, litBars, meterStep, permissionLabel, sendState, windowLabel } from "./controls";

describe("composer controls", () => {
  it("labels permission modes and efforts like the desktop", () => {
    expect(permissionLabel(undefined)).toBe("Manual");
    expect(permissionLabel("acceptEdits")).toBe("Accept edits");
    expect(effortLabel(null)).toBe("Default");
    expect(effortLabel("xhigh")).toBe("Extra high");
  });

  it("hides, greys or opens the effort control by how many levels the model has", () => {
    expect(effortTrigger(false, 5)).toBe("hidden");
    expect(effortTrigger(true, 1)).toBe("disabled");
    expect(effortTrigger(true, 0)).toBe("disabled");
    expect(effortTrigger(true, 3)).toBe("enabled");
  });

  it("lights the meter up to the chosen level, and leaves it dark without one", () => {
    expect(meterStep(["low", "medium", "high"], "medium")).toBe(1);
    expect(meterStep(["low", "medium"], null)).toBeUndefined();
    expect(litBars(undefined, 3)).toBe(0);
    expect([0, 1, 2].map((position) => litBars(position, 3))).toEqual([1, 2, 4]);
    expect(litBars(0, 1)).toBe(1);
  });

  it("turns the send button into stop only while the agent works and nothing is typed", () => {
    expect(sendState(true, true)).toBe("stop");
    expect(sendState(true, false)).toBe("idle");
    expect(sendState(false, true)).toBe("ready");
  });

  it("writes a context window like 200K or 1M", () => {
    expect(windowLabel(200_000)).toBe("200K");
    expect(windowLabel(1_000_000)).toBe("1M");
    expect(windowLabel(900)).toBe("900");
  });
});
