export const DEFAULT_PANEL_WIDTH = 300;
export const MIN_PANEL_WIDTH = 240;
export const MAX_PANEL_WIDTH = 560;

const STORAGE_KEY = "krad-web-files-width";

export function clampWidth(width: number): number {
  if (!Number.isFinite(width)) return DEFAULT_PANEL_WIDTH;
  return Math.min(MAX_PANEL_WIDTH, Math.max(MIN_PANEL_WIDTH, Math.round(width)));
}

export function parseWidth(text: string | null): number {
  if (text === null || text.trim() === "") return DEFAULT_PANEL_WIDTH;
  return clampWidth(Number(text));
}

export function readWidth(storage: Pick<Storage, "getItem">): number {
  return parseWidth(storage.getItem(STORAGE_KEY));
}

export function writeWidth(storage: Pick<Storage, "setItem">, width: number): void {
  storage.setItem(STORAGE_KEY, String(clampWidth(width)));
}

export function resizedWidth(start: number, delta: number): number {
  return clampWidth(start + delta);
}

export function panelStyle(width: number): Record<string, string> {
  return { [WIDTH_PROPERTY]: `${clampWidth(width)}px` };
}

const WIDTH_PROPERTY = "--krad-web-side-panel-w";
