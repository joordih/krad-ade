import type { ChatMessage } from "../../../protocol/ChatMessage";

export type SearchHit = { index: number; at: number; snippet: string };

const SNIPPET_RADIUS = 44;
const ELLIPSIS = "…";

export function snippetAround(text: string, at: number, radius = SNIPPET_RADIUS): string {
  const start = Math.max(0, at - radius);
  const end = Math.min(text.length, at + radius);
  const body = text.slice(start, end).replace(/\s+/g, " ").trim();
  return `${start > 0 ? ELLIPSIS : ""}${body}${end < text.length ? ELLIPSIS : ""}`;
}

export function searchTranscript(messages: readonly ChatMessage[], query: string): SearchHit[] {
  const wanted = query.trim().toLowerCase();
  if (!wanted) return [];
  const hits: SearchHit[] = [];
  messages.forEach((message, index) => {
    const text = message.text;
    const haystack = text.toLowerCase();
    let at = haystack.indexOf(wanted);
    while (at >= 0) {
      hits.push({ index, at, snippet: snippetAround(text, at) });
      at = haystack.indexOf(wanted, at + wanted.length);
    }
  });
  return hits;
}

export function stepHit(total: number, active: number, forward: boolean): number {
  if (total <= 0) return 0;
  const current = Math.min(Math.max(active, 0), total - 1);
  return (current + (forward ? 1 : total - 1)) % total;
}

export function activeHit(hits: readonly SearchHit[], active: number): SearchHit | undefined {
  return hits.length > 0 ? hits[Math.min(Math.max(active, 0), hits.length - 1)] : undefined;
}
