export type TerminalMatch = { row: number; column: number; length: number };

export function findLineMatches(text: string, query: string, caseSensitive: boolean): { column: number; length: number }[] {
  if (query === "") return [];
  const haystack = caseSensitive ? text : text.toLowerCase();
  const needle = caseSensitive ? query : query.toLowerCase();
  const found: { column: number; length: number }[] = [];
  let from = 0;
  while (from <= haystack.length - needle.length) {
    const column = haystack.indexOf(needle, from);
    if (column < 0) break;
    found.push({ column, length: needle.length });
    from = column + Math.max(needle.length, 1);
  }
  return found;
}

export function findMatches(lines: readonly string[], query: string, caseSensitive: boolean): TerminalMatch[] {
  const matches: TerminalMatch[] = [];
  lines.forEach((line, row) => {
    for (const match of findLineMatches(line, query, caseSensitive)) matches.push({ row, ...match });
  });
  return matches;
}

export function nextMatchIndex(current: number, total: number, step: number): number {
  if (total <= 0) return 0;
  return ((current + step) % total + total) % total;
}

export function searchStatus(index: number, total: number, hasQuery: boolean): string {
  if (!hasQuery) return "Type to search";
  if (total === 0) return "No matches";
  return `${Math.min(index + 1, total)} / ${total}`;
}

export function scrollForRow(row: number, scrollback: number, rows: number): number {
  const top = Math.max(0, row - Math.floor(rows / 2));
  return Math.max(0, Math.min(scrollback, scrollback - top));
}

export function viewportRow(row: number, scrollback: number, viewportY: number): number {
  return row - (scrollback - Math.max(0, viewportY));
}

export function matchAtColumn(matches: readonly TerminalMatch[], row: number, column: number): TerminalMatch | undefined {
  return matches.find((match) => match.row === row && column >= match.column && column < match.column + match.length);
}
