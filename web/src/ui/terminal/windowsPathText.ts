const NAMES = /[^\\/]+/g;

const UNCLEAR = [
  /[,;] /,
  / {2,}/,
  / && /,
  / \((?=[^()]*$)/,
  / \[[^\]]*\] /,
  / (?:at|in|see|from|then|error|warning|failed|found) /,
  / (?:error|warning|issue|problem|failure|failed|panicked|found|mismatch)\b.* (?:at|in|see|from|on) /i,
  /\.[A-Za-z]\w* (?:[a-z]+ )+/,
];

export function endsClearly(path: string): boolean {
  return (path.match(NAMES) ?? []).every((name) => !UNCLEAR.some((mark) => mark.test(name)));
}
