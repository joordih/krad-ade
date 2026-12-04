import type { SessionPlace } from "./sessions";

export const NAVIGATION_LIMIT = 50;

export type NavigationDirection = "back" | "forward";

export type Navigation = { entries: readonly SessionPlace[]; index: number };

export const EMPTY_NAVIGATION: Navigation = { entries: [], index: -1 };

export function samePlace(left: SessionPlace | undefined, right: SessionPlace | undefined): boolean {
  if (!left || !right) return left === right;
  return left.runtime === right.runtime && left.environment === right.environment && left.session === right.session;
}

export function currentNavigation(navigation: Navigation): SessionPlace | undefined {
  return navigation.entries[navigation.index];
}

export function pushNavigation(navigation: Navigation, place: SessionPlace): Navigation {
  if (samePlace(currentNavigation(navigation), place)) return navigation;
  const kept = navigation.index >= 0 ? navigation.entries.slice(0, navigation.index + 1) : [];
  const entries = [...kept, place].slice(-NAVIGATION_LIMIT);
  return { entries, index: entries.length - 1 };
}

export function canStepNavigation(navigation: Navigation, direction: NavigationDirection): boolean {
  if (direction === "back") return navigation.index > 0;
  return navigation.index >= 0 && navigation.index < navigation.entries.length - 1;
}

export function stepNavigation(navigation: Navigation, direction: NavigationDirection): Navigation {
  if (!canStepNavigation(navigation, direction)) return navigation;
  return { ...navigation, index: navigation.index + (direction === "back" ? -1 : 1) };
}
