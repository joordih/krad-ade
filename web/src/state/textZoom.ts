export const TEXT_ZOOM_KEY = "krad-web-text-zoom";
export const TEXT_ZOOM_DEFAULT = 1;
export const TEXT_ZOOM_MIN = 0.8;
export const TEXT_ZOOM_MAX = 1.6;
export const TEXT_ZOOM_STEP = 0.1;
export const TEXT_ZOOM_PROPERTY = "zoom";

const ZOOM_PRECISION = 10;

type ZoomStorage = Pick<Storage, "getItem" | "setItem">;

export type ZoomRoot = { style: Pick<CSSStyleDeclaration, "setProperty"> };

function rounded(value: number): number {
  return Math.round(value * ZOOM_PRECISION) / ZOOM_PRECISION;
}

export function clampTextZoom(value: number): number {
  if (!Number.isFinite(value)) return TEXT_ZOOM_DEFAULT;
  return rounded(Math.min(TEXT_ZOOM_MAX, Math.max(TEXT_ZOOM_MIN, value)));
}

export function parseTextZoom(raw: string | null): number {
  if (raw === null || raw.trim() === "") return TEXT_ZOOM_DEFAULT;
  return clampTextZoom(Number(raw));
}

export function readTextZoom(storage: ZoomStorage = localStorage): number {
  try {
    return parseTextZoom(storage.getItem(TEXT_ZOOM_KEY));
  } catch {
    return TEXT_ZOOM_DEFAULT;
  }
}

export function writeTextZoom(storage: ZoomStorage = localStorage, zoom: number): void {
  try {
    storage.setItem(TEXT_ZOOM_KEY, String(clampTextZoom(zoom)));
  } catch {
    return;
  }
}

export function largerTextZoom(zoom: number): number {
  return clampTextZoom(zoom + TEXT_ZOOM_STEP);
}

export function smallerTextZoom(zoom: number): number {
  return clampTextZoom(zoom - TEXT_ZOOM_STEP);
}

export function resetTextZoom(): number {
  return TEXT_ZOOM_DEFAULT;
}

export function applyTextZoom(root: ZoomRoot, zoom: number): void {
  root.style.setProperty(TEXT_ZOOM_PROPERTY, String(clampTextZoom(zoom)));
}
