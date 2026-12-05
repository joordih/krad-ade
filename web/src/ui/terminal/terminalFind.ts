export type TerminalMatch = { row: number; column: number; length: number };
export type TerminalHighlight = { row: number; column: number; length: number; active: boolean };

export function isRegexValid(query: string): boolean {
  try {
    new RegExp(query);
    return true;
  } catch {
    return false;
  }
}

function lineMatches(text: string, query: string, caseSensitive: boolean, regex: boolean): { column: number; length: number }[] {
  if (query === "") return [];
  if (!regex) {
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
  try {
    const pattern = new RegExp(query, caseSensitive ? "g" : "gi");
    return Array.from(text.matchAll(pattern), (match) => ({ column: match.index ?? 0, length: match[0].length }));
  } catch {
    return [];
  }
}

export function findLineMatches(text: string, query: string, caseSensitive: boolean, regex = false): { column: number; length: number }[] {
  return lineMatches(text, query, caseSensitive, regex);
}

export function findMatches(lines: readonly string[], query: string, caseSensitive: boolean, regex = false): TerminalMatch[] {
  const matches: TerminalMatch[] = [];
  lines.forEach((line, row) => {
    for (const match of findLineMatches(line, query, caseSensitive, regex)) matches.push({ row, ...match });
  });
  return matches;
}

export function nextMatchIndex(current: number, total: number, step: number): number {
  if (total <= 0) return 0;
  return ((current + step) % total + total) % total;
}

export function searchStatus(index: number, total: number, hasQuery: boolean, invalid = false): string {
  if (invalid) return "Invalid regex";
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

export function highlightRanges(
  matches: readonly TerminalMatch[],
  active: number,
  scrollback: number,
  viewportY: number,
  rows: number,
): TerminalHighlight[] {
  const highlights: TerminalHighlight[] = [];
  matches.forEach((match, index) => {
    const row = viewportRow(match.row, scrollback, viewportY);
    if (row < 0 || row >= rows) return;
    highlights.push({ row, column: match.column, length: match.length, active: index === active });
  });
  return highlights;
}

export function matchAtColumn(matches: readonly TerminalMatch[], row: number, column: number): TerminalMatch | undefined {
  return matches.find((match) => match.row === row && column >= match.column && column < match.column + match.length);
}
