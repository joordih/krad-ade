import { describe, expect, it } from "vitest";
import {
  canStepNavigation,
  currentNavigation,
  EMPTY_NAVIGATION,
  NAVIGATION_LIMIT,
  pushNavigation,
  samePlace,
  stepNavigation,
  type Navigation,
} from "./navigation";
import type { SessionPlace } from "./sessions";

function place(session: number, environment = "main"): SessionPlace {
  return { runtime: "local", environment, session };
}

describe("session navigation", () => {
  it("starts empty and compares places by identity", () => {
    expect(EMPTY_NAVIGATION).toEqual({ entries: [], index: -1 });
    expect(currentNavigation(EMPTY_NAVIGATION)).toBeUndefined();
    expect(samePlace(place(1), place(1))).toBe(true);
    expect(samePlace(place(1), place(2))).toBe(false);
    expect(samePlace(place(1, "a"), place(1, "b"))).toBe(false);
    expect(samePlace(undefined, undefined)).toBe(true);
    expect(samePlace(place(1), undefined)).toBe(false);
    expect(samePlace({ runtime: "runner:1", environment: "main", session: 1 }, place(1))).toBe(false);
  });

  it("pushes places and ignores the current one", () => {
    const first = pushNavigation(EMPTY_NAVIGATION, place(1));
    expect(first.entries.map((entry) => entry.session)).toEqual([1]);
    expect(first.index).toBe(0);
    expect(pushNavigation(first, place(1))).toBe(first);
    const second = pushNavigation(first, place(2));
    expect(second.entries.map((entry) => entry.session)).toEqual([1, 2]);
    expect(second.index).toBe(1);
    expect(currentNavigation(second)).toEqual(place(2));
  });

  it("drops the forward branch when a new place is pushed after going back", () => {
    const first = pushNavigation(EMPTY_NAVIGATION, place(1));
    const second = pushNavigation(first, place(2));
    const third = pushNavigation(second, place(3));
    const back = stepNavigation(third, "back");
    expect(back.index).toBe(1);
    expect(canStepNavigation(back, "forward")).toBe(true);
    const branched = pushNavigation(back, place(4));
    expect(branched.entries.map((entry) => entry.session)).toEqual([1, 2, 4]);
    expect(branched.index).toBe(2);
  });

  it("steps back and forward without leaving the bounds", () => {
    const first = pushNavigation(EMPTY_NAVIGATION, place(1));
    const second = pushNavigation(first, place(2));
    expect(canStepNavigation(first, "back")).toBe(false);
    expect(stepNavigation(first, "back")).toBe(first);
    expect(canStepNavigation(first, "forward")).toBe(false);
    const back = stepNavigation(second, "back");
    expect(currentNavigation(back)).toEqual(place(1));
    expect(canStepNavigation(back, "forward")).toBe(true);
    const forward = stepNavigation(back, "forward");
    expect(currentNavigation(forward)).toEqual(place(2));
    expect(canStepNavigation(forward, "forward")).toBe(false);
    expect(stepNavigation(forward, "forward")).toBe(forward);
    expect(stepNavigation(EMPTY_NAVIGATION, "back")).toBe(EMPTY_NAVIGATION);
    expect(stepNavigation(EMPTY_NAVIGATION, "forward")).toBe(EMPTY_NAVIGATION);
  });

  it("keeps only the newest entries within the limit", () => {
    let navigation: Navigation = EMPTY_NAVIGATION;
    for (let index = 0; index <= NAVIGATION_LIMIT + 5; index += 1) navigation = pushNavigation(navigation, place(index));
    expect(navigation.entries).toHaveLength(NAVIGATION_LIMIT);
    expect(navigation.entries[0]).toEqual(place(6));
    expect(currentNavigation(navigation)).toEqual(place(NAVIGATION_LIMIT + 5));
    expect(navigation.index).toBe(NAVIGATION_LIMIT - 1);
  });
});
