export type NoteMatch = { start: number; end: number };

export type NoteShortcut = "bold" | "italic" | "link" | "code" | "save" | "find";

const SHORTCUTS: Record<string, NoteShortcut> = {
  b: "bold",
  i: "italic",
  k: "link",
  e: "code",
  s: "save",
  f: "find",
};

export function findMatches(text: string, query: string): NoteMatch[] {
  const needle = query.trim().toLowerCase();
  if (needle === "") return [];
  const haystack = text.toLowerCase();
  const matches: NoteMatch[] = [];
  let at = haystack.indexOf(needle);
  while (at >= 0) {
    matches.push({ start: at, end: at + needle.length });
    at = haystack.indexOf(needle, at + needle.length);
  }
  return matches;
}

export function stepMatch(current: number, count: number, delta: number): number {
  if (count <= 0) return 0;
  return ((current + delta) % count + count) % count;
}

export function noteShortcutOf(event: { key: string; metaKey: boolean; ctrlKey: boolean; altKey: boolean }): NoteShortcut | undefined {
  if (!event.metaKey && !event.ctrlKey) return undefined;
  if (event.altKey) return undefined;
  return SHORTCUTS[event.key.toLowerCase()];
}
