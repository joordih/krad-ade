import type { DirEntry } from "../../protocol/DirEntry";

export type SelectMode = "only" | "toggle" | "range";

export type FileSelection = {
  entries: readonly DirEntry[];
  anchor?: string;
};

export const EMPTY_SELECTION: FileSelection = { entries: [] };

export function selectedPaths(selection: FileSelection): string[] {
  return selection.entries.map((entry) => entry.path);
}

export function isSelected(selection: FileSelection, path: string): boolean {
  return selection.entries.some((entry) => entry.path === path);
}

function withoutPath(selection: FileSelection, path: string): FileSelection {
  return {
    entries: selection.entries.filter((entry) => entry.path !== path),
    anchor: selection.anchor === path ? undefined : selection.anchor,
  };
}

export function clickSelection(
  selection: FileSelection,
  entry: DirEntry,
  mode: SelectMode,
  visible: readonly DirEntry[],
): FileSelection {
  if (mode === "toggle") {
    if (isSelected(selection, entry.path)) return withoutPath(selection, entry.path);
    return { entries: [...selection.entries, entry], anchor: entry.path };
  }
  if (mode === "range") {
    const anchor = selection.anchor && visible.some((candidate) => candidate.path === selection.anchor) ? selection.anchor : entry.path;
    const from = visible.findIndex((candidate) => candidate.path === anchor);
    const to = visible.findIndex((candidate) => candidate.path === entry.path);
    if (from < 0 || to < 0) return { entries: [entry], anchor: entry.path };
    const first = Math.min(from, to);
    const last = Math.max(from, to);
    return { entries: visible.slice(first, last + 1), anchor };
  }
  return { entries: [entry], anchor: entry.path };
}

export function selectAll(entries: readonly DirEntry[]): FileSelection {
  return { entries: [...entries], anchor: entries[0]?.path };
}

export function clearMissing(selection: FileSelection, visible: readonly DirEntry[]): FileSelection {
  const paths = new Set(visible.map((entry) => entry.path));
  const entries = selection.entries.filter((entry) => paths.has(entry.path));
  if (entries.length === selection.entries.length) return selection;
  return { entries, anchor: selection.anchor && paths.has(selection.anchor) ? selection.anchor : entries[0]?.path };
}
