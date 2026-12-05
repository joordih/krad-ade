import type { VaultNoteText } from "../protocol/VaultNoteText";

export const NOTE_EXTENSION = "md";
export const NOTE_EXTENSION_DOT = ".md";
export const DEFAULT_NOTE_TITLE = "Untitled";
export const DEFAULT_FOLDER_NAME = "New folder";
export const NOTE_SEARCH_LIMIT = 8;
export const FRONT_MATTER = "---";

export type NoteLinkSyntax = "wiki" | "markdown";

export type NoteLink = {
  target: string;
  heading: string | undefined;
  alias: string | undefined;
  embed: boolean;
  syntax: NoteLinkSyntax;
  line: number;
  text: string;
};

export type Heading = { level: number; text: string; line: number };

export type NoteProperties = Record<string, string>;

export type ParsedNote = { properties: NoteProperties; body: string; bodyLine: number };

const FENCE = /^\s*(```|~~~)/;
const WIKI = /(!?)\[\[([^\]]+)\]\]/g;
const MARKDOWN_LINK = /(!?)\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g;
const HEADING = /^(#{1,6}) (.*)$/;
const PROPERTY = /^([A-Za-z0-9_-]+):\s*(.*)$/;
const LIST_ITEM = /^\s*-\s+(.*)$/;
const TAG_CHAR = /[A-Za-z0-9_/-]/;
const DIGITS = /^\d+$/;
const EXTERNAL = /:\/\//;
const MAILTO = "mailto:";

export function nameOf(path: string): string {
  const at = path.lastIndexOf("/");
  return at < 0 ? path : path.slice(at + 1);
}

export function parentOf(path: string): string {
  const at = path.lastIndexOf("/");
  return at < 0 ? "" : path.slice(0, at);
}

export function stemOf(path: string): string {
  const name = nameOf(path);
  return name.toLowerCase().endsWith(NOTE_EXTENSION_DOT) ? name.slice(0, -NOTE_EXTENSION_DOT.length) : name;
}

export function noteName(path: string): string {
  return stemOf(path);
}

export function titleFromStem(stem: string): string {
  const words = stem.replace(/[-_]/g, " ").trim();
  if (words === "") return "";
  return words.charAt(0).toUpperCase() + words.slice(1);
}

export function noteDepth(path: string): number {
  return path === "" ? 0 : path.split("/").length;
}

export function isExternal(target: string): boolean {
  return EXTERNAL.test(target) || target.toLowerCase().startsWith(MAILTO);
}

function cleanValue(raw: string): string {
  let value = raw.trim();
  if (value.startsWith("[") && value.endsWith("]")) value = value.slice(1, -1);
  return value.replace(/^["']|["']$/g, "").trim();
}

function parseProperties(lines: readonly string[]): NoteProperties {
  const properties: NoteProperties = {};
  let key: string | undefined;
  for (const raw of lines) {
    const item = LIST_ITEM.exec(raw);
    if (item && key !== undefined) {
      const value = cleanValue(item[1] ?? "");
      if (value !== "") properties[key] = properties[key] ? `${properties[key]}, ${value}` : value;
      continue;
    }
    const pair = PROPERTY.exec(raw);
    const name = pair?.[1];
    if (!name) continue;
    key = name;
    properties[name] = cleanValue(pair?.[2] ?? "");
  }
  return properties;
}

export function parseNote(text: string): ParsedNote {
  const lines = text.split("\n");
  if ((lines[0] ?? "").trim() !== FRONT_MATTER) return { properties: {}, body: text, bodyLine: 0 };
  let close = -1;
  for (let index = 1; index < lines.length; index += 1) {
    if ((lines[index] ?? "").trim() === FRONT_MATTER) {
      close = index;
      break;
    }
  }
  if (close < 0) return { properties: {}, body: text, bodyLine: 0 };
  return {
    properties: parseProperties(lines.slice(1, close)),
    body: lines.slice(close + 1).join("\n"),
    bodyLine: close + 1,
  };
}

export function propertyList(properties: NoteProperties, key: string): string[] {
  const raw = properties[key];
  if (!raw) return [];
  return raw
    .split(",")
    .map((item) => cleanValue(item))
    .filter((item) => item !== "");
}

function proseLines(body: string): Array<{ index: number; text: string }> {
  const lines = body.split("\n");
  const prose: Array<{ index: number; text: string }> = [];
  let fenced = false;
  lines.forEach((line, index) => {
    if (FENCE.test(line)) {
      fenced = !fenced;
      return;
    }
    if (fenced) return;
    prose.push({ index, text: line.replace(/`[^`]*`/g, "") });
  });
  return prose;
}

function decodeTarget(raw: string): string {
  return raw.replace(/%20/g, " ").trim();
}

function splitHeading(raw: string): { target: string; heading: string | undefined } {
  const at = raw.indexOf("#");
  if (at < 0) return { target: decodeTarget(raw), heading: undefined };
  const heading = raw.slice(at + 1).trim();
  return { target: decodeTarget(raw.slice(0, at)), heading: heading === "" ? undefined : heading };
}

function wikiLink(content: string, embed: boolean, line: number, text: string): NoteLink {
  const bar = content.indexOf("|");
  const left = bar < 0 ? content : content.slice(0, bar);
  const alias = bar < 0 ? undefined : content.slice(bar + 1).trim();
  const split = splitHeading(left);
  return {
    target: split.target,
    heading: split.heading,
    alias: alias === "" ? undefined : alias,
    embed,
    syntax: "wiki",
    line,
    text,
  };
}

function markdownLink(target: string, embed: boolean, line: number, text: string): NoteLink {
  const split = splitHeading(target);
  return { target: split.target, heading: split.heading, alias: undefined, embed, syntax: "markdown", line, text };
}

export function noteLinks(body: string): NoteLink[] {
  const links: NoteLink[] = [];
  for (const { index, text } of proseLines(body)) {
    for (const match of text.matchAll(WIKI)) {
      const content = match[2];
      if (!content) continue;
      links.push(wikiLink(content, match[1] === "!", index, text));
    }
    const rest = text.replace(WIKI, " ");
    for (const match of rest.matchAll(MARKDOWN_LINK)) {
      const target = match[3];
      if (!target) continue;
      links.push(markdownLink(target, match[1] === "!", index, text));
    }
  }
  return links;
}

export function outline(body: string): Heading[] {
  const headings: Heading[] = [];
  for (const { index, text } of proseLines(body)) {
    const match = HEADING.exec(text);
    const marks = match?.[1];
    if (!match || !marks) continue;
    headings.push({ level: marks.length, text: (match[2] ?? "").trim().replace(/#+$/, "").trim(), line: index });
  }
  return headings;
}

function addLineTags(line: string, from: number, found: Set<string>): void {
  let at = line.indexOf("#", from);
  while (at >= 0) {
    const before = at === from ? "" : (line[at - 1] ?? "");
    if (at === from || /\s/.test(before)) {
      let end = at + 1;
      while (end < line.length && TAG_CHAR.test(line[end] ?? "")) end += 1;
      const tag = line.slice(at + 1, end).replace(/\/+$/, "");
      if (tag !== "" && !DIGITS.test(tag)) found.add(tag);
      at = end;
      continue;
    }
    at = line.indexOf("#", at + 1);
  }
}

export function noteTags(body: string): string[] {
  const found = new Set<string>();
  for (const { text } of proseLines(body)) {
    const heading = HEADING.exec(text);
    const space = text.indexOf(" ");
    const from = heading && space >= 0 ? space + 1 : 0;
    if (from < text.length) addLineTags(text, from, found);
  }
  return [...found];
}

export function noteTitle(body: string): string | undefined {
  for (const { text } of proseLines(body)) {
    if (text.startsWith("# ")) {
      const title = text.slice(2).trim();
      if (title !== "") return title;
    }
  }
  return undefined;
}

export function noteTexts(texts: readonly VaultNoteText[]): ParsedNote[] {
  return texts.map(({ text }) => parseNote(text));
}

export function wikiToMarkdown(body: string): string {
  return body.replace(WIKI, (_whole, embed: string, content: string) => {
    const bar = content.indexOf("|");
    const left = bar < 0 ? content : content.slice(0, bar);
    const alias = bar < 0 ? undefined : content.slice(bar + 1).trim();
    const target = left.replace(/%20/g, " ");
    const pieces = left.split("#");
    const label = alias && alias !== "" ? alias : pieces[0] !== "" ? (pieces[0] ?? left) : (pieces[1] ?? left);
    return `${embed === "!" ? "!" : ""}[${label}](krad-note:${encodeURIComponent(target)})`;
  });
}
