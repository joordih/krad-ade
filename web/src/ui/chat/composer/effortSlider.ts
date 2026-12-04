import type { Effort } from "../../../protocol/Effort";

const EMPTY_INDEX = 0;

export function effortIndex(efforts: readonly Effort[], effort: Effort | null, fallback: Effort | null): number {
  const shown = effort ?? fallback;
  const at = shown ? efforts.indexOf(shown) : -1;
  if (at >= 0) return at;
  return efforts.length > 0 ? EMPTY_INDEX : 0;
}

export function effortAt(efforts: readonly Effort[], index: number): Effort | undefined {
  if (efforts.length === 0) return undefined;
  return efforts[Math.min(Math.max(Math.round(index), 0), efforts.length - 1)];
}

export function effortShare(index: number, steps: number): number {
  if (steps <= 1) return steps === 1 ? 1 : 0;
  return Math.min(Math.max(index, 0), steps - 1) / (steps - 1);
}

export function effortStep(index: number, steps: number, forward: boolean): number {
  if (steps <= 1) return 0;
  return Math.min(Math.max(index + (forward ? 1 : -1), 0), steps - 1);
}
