export type CopyPoint = { row: number; column: number };
export type CopyMode = { cursor: CopyPoint; anchor: CopyPoint | null };
export type CopyBounds = { rows: number; columns: number; pageSize: number };
export type CopyAction =
  | "left"
  | "right"
  | "up"
  | "down"
  | "lineStart"
  | "lineEnd"
  | "bufferStart"
  | "bufferEnd"
  | "pageUp"
  | "pageDown"
  | "anchor"
  | "copy"
  | "exit";

export type CopyRange = { row: number; start: number; length: number };
export type CopyView = { cursor: CopyPoint | null; ranges: CopyRange[] };

type KeyLike = { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean };

export function copyActionFor(event: KeyLike): CopyAction | undefined {
  if (event.metaKey || event.ctrlKey || event.altKey) return undefined;
  switch (event.key) {
    case "Escape":
      return "exit";
    case "ArrowLeft":
    case "h":
      return "left";
    case "ArrowRight":
    case "l":
      return "right";
    case "ArrowUp":
    case "k":
      return "up";
    case "ArrowDown":
    case "j":
      return "down";
    case "Home":
    case "0":
      return "lineStart";
    case "End":
    case "$":
      return "lineEnd";
    case "PageUp":
      return "pageUp";
    case "PageDown":
      return "pageDown";
    case "g":
      return event.shiftKey ? "bufferEnd" : "bufferStart";
    case "G":
      return "bufferEnd";
    case " ":
      return "anchor";
    case "y":
    case "Enter":
      return "copy";
    default:
      return undefined;
  }
}

export function startCopyMode(row: number, column = 0): CopyMode {
  return { cursor: { row: Math.max(0, row), column: Math.max(0, column) }, anchor: null };
}

export function moveCopyCursor(mode: CopyMode, action: CopyAction, bounds: CopyBounds): CopyMode {
  const { row, column } = mode.cursor;
  const lastRow = Math.max(0, bounds.rows - 1);
  const lastColumn = Math.max(0, bounds.columns - 1);
  switch (action) {
    case "left":
      return { ...mode, cursor: { row, column: Math.max(0, column - 1) } };
    case "right":
      return { ...mode, cursor: { row, column: Math.min(lastColumn, column + 1) } };
    case "up":
      return { ...mode, cursor: { row: Math.max(0, row - 1), column } };
    case "down":
      return { ...mode, cursor: { row: Math.min(lastRow, row + 1), column } };
    case "lineStart":
      return { ...mode, cursor: { row, column: 0 } };
    case "lineEnd":
      return { ...mode, cursor: { row, column: lastColumn } };
    case "bufferStart":
      return { ...mode, cursor: { row: 0, column } };
    case "bufferEnd":
      return { ...mode, cursor: { row: lastRow, column } };
    case "pageUp":
      return { ...mode, cursor: { row: Math.max(0, row - bounds.pageSize), column } };
    case "pageDown":
      return { ...mode, cursor: { row: Math.min(lastRow, row + bounds.pageSize), column } };
    case "anchor":
      return { ...mode, anchor: mode.anchor ? null : mode.cursor };
    case "copy":
    case "exit":
      return mode;
  }
}

export function copySelection(mode: CopyMode): { start: CopyPoint; end: CopyPoint } | null {
  if (!mode.anchor) return null;
  const before = (left: CopyPoint, right: CopyPoint) => left.row < right.row || (left.row === right.row && left.column <= right.column);
  return before(mode.cursor, mode.anchor) ? { start: mode.cursor, end: mode.anchor } : { start: mode.anchor, end: mode.cursor };
}

export function copyText(mode: CopyMode, lines: readonly string[]): string {
  const selection = copySelection(mode);
  if (!selection) return (lines[mode.cursor.row] ?? "").trim();
  const parts: string[] = [];
  for (let row = selection.start.row; row <= selection.end.row; row += 1) {
    const line = lines[row] ?? "";
    const start = row === selection.start.row ? selection.start.column : 0;
    const end = row === selection.end.row ? selection.end.column + 1 : line.length;
    parts.push(line.slice(start, Math.max(start, end)));
  }
  return parts.join("\n").trimEnd();
}

export function copyView(mode: CopyMode, scrollback: number, viewportY: number, rows: number, columns: number): CopyView {
  const top = scrollback - Math.max(0, viewportY);
  const selection = copySelection(mode);
  const ranges: CopyRange[] = [];
  if (selection) {
    for (let row = selection.start.row; row <= selection.end.row; row += 1) {
      const viewport = row - top;
      if (viewport < 0 || viewport >= rows) continue;
      const start = row === selection.start.row ? selection.start.column : 0;
      const end = row === selection.end.row ? selection.end.column + 1 : columns;
      const length = Math.max(0, Math.min(columns, end) - Math.min(start, columns));
      if (length > 0) ranges.push({ row: viewport, start: Math.min(start, columns), length });
    }
  }
  const cursorRow = mode.cursor.row - top;
  return {
    cursor: cursorRow >= 0 && cursorRow < rows ? { row: cursorRow, column: mode.cursor.column } : null,
    ranges,
  };
}
