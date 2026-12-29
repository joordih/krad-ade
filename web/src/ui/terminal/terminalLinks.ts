import { isAbsolutePath, joinPath, normalizePath } from "../../state/paths";
import { endsClearly } from "./windowsPathText";

export type FileLink = { text: string; path: string; line: number; column?: number; start: number; end: number };
export type WebLink = { text: string; start: number; end: number };

const LINK_START = /(?<![\w./\\:-])/.source;
const LINE_AND_COLUMN = /:\d+(?::\d+)?(?![\w\\/])/.source;
const POSITION_AT_END = /:(\d+)(?::(\d+))?$/;
const EXTENSION = /\.[A-Za-z][\w.-]*/.source;
const NAME_CHARACTER = /[^\\/:*?"<>|\s]/.source;
const WINDOWS_NAME = `${NAME_CHARACTER}+(?: +${NAME_CHARACTER}+)*`;
const DRIVE = /(?<!\w|(?<!\/\/)\/)[A-Za-z]:/.source;
const EXTENDED_DRIVE = /(?<![\w./\\])\\\\[?.]\\[A-Za-z]:/.source;
const SHARE = String.raw`(?<![\w./\\])\\\\(?:[?.]\\)?${NAME_CHARACTER}+`;
const WINDOWS_ROOT = String.raw`(?:${DRIVE}|${EXTENDED_DRIVE}|${SHARE})[\\/]+`;
const WINDOWS_FILE = String.raw`${WINDOWS_ROOT}(?:${WINDOWS_NAME}[\\/]+)*${WINDOWS_NAME}${EXTENSION}`;
const PLAIN_FILE = `${LINK_START}${/(?:\.{1,2}[\\/]|\/)?(?:[\w@.+-]+[\\/])*[\w@.+-]+/.source}${EXTENSION}`;
const QUOTED_FILE = `(?<=(?<quote>["'\`]))(?<quoted>${WINDOWS_FILE})(?:${LINE_AND_COLUMN}(?=\\k<quote>)|\\k<quote>${LINE_AND_COLUMN})`;
const BARE_FILE = `(?:(?<windows>${WINDOWS_FILE})|(?<plain>${PLAIN_FILE}))${LINE_AND_COLUMN}`;
const FILE_LINK = new RegExp(`${QUOTED_FILE}|${BARE_FILE}`, "g");
const WEB_LINK = /\bhttps?:\/\/[^\s<>"'`]+/g;
const TRAILING_WEB_PUNCTUATION = /[.,;:!?)\]}>]+$/;

export function fileLinksIn(text: string): FileLink[] {
  const links: FileLink[] = [];
  for (const match of text.matchAll(FILE_LINK)) {
    const { quoted, windows, plain } = match.groups ?? {};
    const path = quoted ?? windows ?? plain;
    const [whole] = match;
    const [, line, column] = POSITION_AT_END.exec(whole) ?? [];
    if (!path || Number(line) === 0 || (windows && !endsClearly(windows))) continue;
    links.push({
      text: whole,
      path,
      line: Number(line),
      column: column === undefined ? undefined : Number(column),
      start: match.index,
      end: match.index + whole.length - 1,
    });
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
