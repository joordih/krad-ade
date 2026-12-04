import type { ToastPlacement } from "../protocol/ToastPlacement";

export type ToastFrame = {
  width: number;
  height: number;
  edge: number;
  top: number;
  sidebar: number;
};

export type ToastPoint = { x: number; y: number };
export type ToastGuides = { x: boolean; y: boolean };
export type ToastSnap = { point: ToastPoint; guides: ToastGuides };
export type ToastSide = "left" | "right";
export type ToastDirection = "down" | "up";
export type ToastOffsets = { left?: number; right?: number; top?: number; bottom?: number };

export type ToastStackLayout = {
  point: ToastPoint;
  side: ToastSide;
  direction: ToastDirection;
  alignItems: "flex-start" | "flex-end";
  flexDirection: "column" | "column-reverse";
};

export const TOAST_PLACEMENT_KEY = "krad-web:toast-placement";
export const TOAST_GRID = 8;
export const TOAST_SNAP_DISTANCE = 6;
export const TOAST_HALF = 0.5;

type PlacementStorage = Pick<Storage, "getItem" | "setItem" | "removeItem">;

function clamp(value: number, low: number, high: number): number {
  return Math.min(high, Math.max(low, value));
}

function clampFraction(value: number): number {
  return clamp(value, 0, 1);
}

function roundPlacement(value: number): number {
  return Math.round(value * 10000) / 10000;
}

export function clampPoint(point: ToastPoint, frame: ToastFrame): ToastPoint {
  const edge = Math.max(0, frame.edge);
  const highX = Math.max(edge, frame.width - edge);
  const highY = Math.max(frame.top, frame.height - edge);
  return {
    x: clamp(Number.isFinite(point.x) ? point.x : highX, edge, highX),
    y: clamp(Number.isFinite(point.y) ? point.y : frame.top, frame.top, highY),
  };
}

export function defaultPoint(frame: ToastFrame): ToastPoint {
  return clampPoint({ x: frame.width - frame.edge, y: frame.top }, frame);
}

export function pointOf(placement: ToastPlacement, frame: ToastFrame): ToastPoint {
  return clampPoint({ x: placement.x * frame.width, y: placement.y * frame.height }, frame);
}

export function placementOf(point: ToastPoint, frame: ToastFrame): ToastPlacement {
  const x = frame.width > 0 ? point.x / frame.width : TOAST_HALF;
  const y = frame.height > 0 ? point.y / frame.height : TOAST_HALF;
  return { x: roundPlacement(clampFraction(x)), y: roundPlacement(clampFraction(y)) };
}

export function sideOf(placement: ToastPlacement): ToastSide {
  return placement.x < TOAST_HALF ? "left" : "right";
}

export function directionOf(placement: ToastPlacement): ToastDirection {
  return placement.y < TOAST_HALF ? "down" : "up";
}

function targets(values: readonly number[]): number[] {
  return [...new Set(values.map((value) => Math.round(value * 1000) / 1000))];
}

function xTargets(frame: ToastFrame): number[] {
  return targets([frame.edge, frame.sidebar + frame.edge, frame.width * TOAST_HALF, frame.width - frame.edge]);
}

function yTargets(frame: ToastFrame): number[] {
  return targets([frame.top, frame.height * TOAST_HALF, frame.height - frame.edge]);
}

function nearest(value: number, candidates: readonly number[]): number | undefined {
  let best: number | undefined;
  for (const candidate of candidates) {
    if (best === undefined || Math.abs(candidate - value) < Math.abs(best - value)) best = candidate;
  }
  return best;
}

function snapAxis(value: number, candidates: readonly number[]): { value: number; guide: boolean } {
  const closest = nearest(value, candidates);
  if (closest !== undefined && Math.abs(closest - value) <= TOAST_SNAP_DISTANCE) {
    return { value: closest, guide: true };
  }
  return { value: Math.round(value / TOAST_GRID) * TOAST_GRID, guide: false };
}

export function snapPoint(point: ToastPoint, frame: ToastFrame, snapping = true): ToastSnap {
  const clamped = clampPoint(point, frame);
  if (!snapping) {
    return {
      point: clampPoint(
        {
          x: Math.round(clamped.x / TOAST_GRID) * TOAST_GRID,
          y: Math.round(clamped.y / TOAST_GRID) * TOAST_GRID,
        },
        frame,
      ),
      guides: { x: false, y: false },
    };
  }
  const x = snapAxis(clamped.x, xTargets(frame));
  const y = snapAxis(clamped.y, yTargets(frame));
  return { point: clampPoint({ x: x.value, y: y.value }, frame), guides: { x: x.guide, y: y.guide } };
}

export function toastStackLayout(placement: ToastPlacement | null | undefined, frame: ToastFrame): ToastStackLayout {
  const point = placement ? pointOf(placement, frame) : defaultPoint(frame);
  const side = placement ? sideOf(placement) : "right";
  const direction = placement ? directionOf(placement) : "down";
  return {
    point,
    side,
    direction,
    alignItems: side === "left" ? "flex-start" : "flex-end",
    flexDirection: direction === "up" ? "column-reverse" : "column",
  };
}

export function toastOffsets(layout: ToastStackLayout, frame: ToastFrame): ToastOffsets {
  const horizontal = layout.side === "left" ? { left: layout.point.x } : { right: frame.width - layout.point.x };
  const vertical = layout.direction === "down" ? { top: layout.point.y } : { bottom: frame.height - layout.point.y };
  return { ...horizontal, ...vertical };
}

function storedPlacement(value: unknown): ToastPlacement | null {
  if (value === null || typeof value !== "object") return null;
  const record = value as Record<string, unknown>;
  if (typeof record.x !== "number" || typeof record.y !== "number") return null;
  if (!Number.isFinite(record.x) || !Number.isFinite(record.y)) return null;
  return { x: roundPlacement(clampFraction(record.x)), y: roundPlacement(clampFraction(record.y)) };
}

export function readStoredPlacement(storage: PlacementStorage = localStorage): ToastPlacement | null {
  try {
    const raw = storage.getItem(TOAST_PLACEMENT_KEY);
    if (!raw) return null;
    return storedPlacement(JSON.parse(raw) as unknown);
  } catch {
    return null;
  }
}

export function writeStoredPlacement(placement: ToastPlacement, storage: PlacementStorage = localStorage): void {
  try {
    storage.setItem(TOAST_PLACEMENT_KEY, JSON.stringify(placement));
  } catch {
    return;
  }
}

export function clearStoredPlacement(storage: PlacementStorage = localStorage): void {
  try {
    storage.removeItem(TOAST_PLACEMENT_KEY);
  } catch {
    return;
  }
}
