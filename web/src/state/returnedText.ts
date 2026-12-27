const LINE_BREAK = "\n";

export function followedEnd(end: number, before: string, after: string): number {
  const shorter = Math.min(before.length, after.length);
  let start = 0;
  while (start < shorter && before[start] === after[start]) start += 1;
  if (end <= start) return end;
  let tail = 0;
  while (tail < shorter - start && before[before.length - 1 - tail] === after[after.length - 1 - tail]) tail += 1;
  return Math.max(end, before.length - tail) - before.length + after.length;
}

function lineEnd(text: string, at: number): number {
  if (at === 0 || text[at - 1] === LINE_BREAK) return at;
  const next = text.indexOf(LINE_BREAK, at);
  return next === -1 ? text.length : next;
}

export function withReturnedText(text: string, returned: string, after: number): { text: string; end: number } {
  if (returned.trim().length === 0) return { text, end: after };
  const at = lineEnd(text, after);
  const kept = text.slice(0, at).replace(/\n+$/, "");
  const rest = kept ? text.slice(at).replace(/^\n+/, "") : text.slice(at);
  const head = kept.trim() ? `${kept}${LINE_BREAK}${returned}` : returned;
  return { text: rest.trim() ? `${head}${LINE_BREAK}${rest}` : head, end: head.length };
}
