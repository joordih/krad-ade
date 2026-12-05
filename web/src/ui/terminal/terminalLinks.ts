export type FileLink = { text: string; path: string; line: number; column?: number; start: number; end: number };
export type WebLink = { text: string; start: number; end: number };

const FILE_LINK =
  /(?<![\w./:-])((?:\.{1,2}\/|\/)?(?:[\w@.+-]+\/)*[\w@.+-]+\.[A-Za-z][\w.-]*):(\d+)(?::(\d+))?(?![\w/])/g;
const WEB_LINK = /\bhttps?:\/\/[^\s<>"'`]+/g;
const TRAILING_WEB_PUNCTUATION = /[.,;:!?)\]}>]+$/;

export function fileLinksIn(text: string): FileLink[] {
  FILE_LINK.lastIndex = 0;
  const links: FileLink[] = [];
  let match = FILE_LINK.exec(text);
  while (match !== null) {
    const whole = match[0];
    const path = match[1];
    const line = Number(match[2]);
    if (path && Number.isFinite(line) && line > 0) {
      links.push({
        text: whole,
        path,
        line,
        column: match[3] === undefined ? undefined : Number(match[3]),
        start: match.index,
        end: match.index + whole.length - 1,
      });
    }
    match = FILE_LINK.exec(text);
  }
  return links;
}

export function webLinksIn(text: string): WebLink[] {
  WEB_LINK.lastIndex = 0;
  const links: WebLink[] = [];
  let match = WEB_LINK.exec(text);
  while (match !== null) {
    const trimmed = match[0].replace(TRAILING_WEB_PUNCTUATION, "");
    if (trimmed.length > 8) {
      links.push({ text: trimmed, start: match.index, end: match.index + trimmed.length - 1 });
    }
    match = WEB_LINK.exec(text);
  }
  return links;
}

export function normalizePath(path: string): string {
  const absolute = path.startsWith("/");
  const parts: string[] = [];
  for (const part of path.split("/")) {
    if (part === "" || part === ".") continue;
    if (part === "..") {
      if (parts.length > 0 && parts.at(-1) !== "..") parts.pop();
      else if (!absolute) parts.push(part);
      continue;
    }
    parts.push(part);
  }
  const joined = parts.join("/");
  if (absolute) return `/${joined}`;
  return joined === "" ? "." : joined;
}

export function resolveFileLink(root: string | null | undefined, path: string): string {
  if (path.startsWith("/")) return normalizePath(path);
  return root ? normalizePath(`${root}/${path}`) : normalizePath(path);
}

export function linkAt<T extends { start: number; end: number }>(links: readonly T[], column: number): T | undefined {
  return links.find((link) => column >= link.start && column <= link.end);
}

export function externalUrl(text: string): string | undefined {
  return /^https?:\/\//i.test(text) ? text : undefined;
}

export function openExternal(text: string): void {
  const url = externalUrl(text);
  if (url) window.open(url, "_blank", "noopener,noreferrer");
}
