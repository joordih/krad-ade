export const TERMINAL_FONT_KEY = "krad-web-terminal-font";
export const MIN_TERMINAL_FONT = 8;
export const MAX_TERMINAL_FONT = 28;
export const TERMINAL_FONT_STEP = 1;
export const DEFAULT_TERMINAL_FONT = 13;
export const CLEAR_SEQUENCE = "\u000c";
export const INTERRUPT_SEQUENCE = "\u0003";

type KeyLike = Pick<KeyboardEvent, "key" | "metaKey" | "ctrlKey" | "altKey">;

export function clampTerminalFont(size: number): number {
  if (!Number.isFinite(size)) return DEFAULT_TERMINAL_FONT;
  return Math.min(MAX_TERMINAL_FONT, Math.max(MIN_TERMINAL_FONT, Math.round(size)));
}

export function zoomTerminalFont(size: number, delta: number): number {
  return clampTerminalFont(size + delta * TERMINAL_FONT_STEP);
}

export function terminalFontPercent(size: number, base: number): number {
  if (!Number.isFinite(size) || !Number.isFinite(base) || base <= 0) return 100;
  return Math.round((size / base) * 100);
}

export function readTerminalFont(storage: Pick<Storage, "getItem">): number | undefined {
  const stored = storage.getItem(TERMINAL_FONT_KEY);
  if (stored === null || stored.trim() === "") return undefined;
  const parsed = Number(stored);
  return Number.isFinite(parsed) ? clampTerminalFont(parsed) : undefined;
}

export function writeTerminalFont(storage: Pick<Storage, "setItem">, size: number): void {
  storage.setItem(TERMINAL_FONT_KEY, String(clampTerminalFont(size)));
}

export function isTerminalSearchShortcut(event: KeyLike): boolean {
  return (event.metaKey || event.ctrlKey) && !event.altKey && event.key.toLowerCase() === "f";
}

export function copiedSelection(text: string): string {
  return text.trim();
}
