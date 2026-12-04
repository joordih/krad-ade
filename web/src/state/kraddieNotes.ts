export const MAX_USE_NOTES = 12;

export function useNoteTitles(text: string, limit = MAX_USE_NOTES): string[] {
  const seen = new Set<string>();
  const titles: string[] = [];
  for (const line of text.split("\n")) {
    const title = line.trim();
    if (!title || seen.has(title)) continue;
    seen.add(title);
    titles.push(title);
    if (titles.length >= limit) break;
  }
  return titles;
}
