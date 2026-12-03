import { describe, expect, it } from "vitest";
import type { Effort } from "../../../protocol/Effort";
import { effortAt, effortIndex, effortShare, effortStep } from "./effortSlider";

const efforts: Effort[] = ["low", "medium", "high"];

describe("effort slider", () => {
  it("finds the current level, falling back to the default and then the first", () => {
    expect(effortIndex(efforts, "high", null)).toBe(2);
    expect(effortIndex(efforts, null, "medium")).toBe(1);
    expect(effortIndex(efforts, null, null)).toBe(0);
    expect(effortIndex([], "high", null)).toBe(0);
  });

  it("reads a level from a slider position", () => {
    expect(effortAt(efforts, 0)).toBe("low");
    expect(effortAt(efforts, 1.4)).toBe("medium");
    expect(effortAt(efforts, 99)).toBe("high");
    expect(effortAt([], 2)).toBeUndefined();
  });

  it("shares the track across the levels", () => {
    expect(effortShare(0, 3)).toBe(0);
    expect(effortShare(1, 3)).toBe(0.5);
    expect(effortShare(2, 3)).toBe(1);
    expect(effortShare(0, 1)).toBe(1);
  });

  it("steps within the level bounds", () => {
    expect(effortStep(1, 3, true)).toBe(2);
    expect(effortStep(2, 3, true)).toBe(2);
    expect(effortStep(0, 3, false)).toBe(0);
    expect(effortStep(0, 1, true)).toBe(0);
  });
});
