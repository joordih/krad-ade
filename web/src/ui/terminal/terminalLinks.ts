import { isAbsolutePath, joinPath, normalizePath } from "../../state/paths";

export type FileLink = { text: string; path: string; line: number; column?: number; start: number; end: number };
export type WebLink = { text: string; start: number; end: number };

const LINK_START = /(?<![\w./\\:-])/.source;
const LINE_AND_COLUMN = /:(\d+)(?::(\d+))?(?![\w\\/])/.source;
const EXTENSION = /\.[A-Za-z][\w.-]*/.source;
const WINDOWS_NAME = /[^\\/:*?"<>|\s][^\\/:*?"<>|\r\n\t]*/.source;
const WINDOWS_ROOT = String.raw`(?:(?:\\\\[?.]\\)?[A-Za-z]:|\\\\(?:[?.]\\)?${WINDOWS_NAME})[\\/]+`;
const WINDOWS_FILE = String.raw`${WINDOWS_ROOT}(?:${WINDOWS_NAME}[\\/]+)*${WINDOWS_NAME}${EXTENSION}`;
const PLAIN_FILE = `${/(?:\.{1,2}[\\/]|\/)?(?:[\w@.+-]+[\\/])*[\w@.+-]+/.source}${EXTENSION}`;
const FILE_LINK = new RegExp(`${LINK_START}(${WINDOWS_FILE}|${PLAIN_FILE})${LINE_AND_COLUMN}`, "g");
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

export function resolveFileLink(root: string | null | undefined, path: string): string {
  return normalizePath(root && !isAbsolutePath(path) ? joinPath(root, path) : path);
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
