import type { VaultEntry } from "../protocol/VaultEntry";
import type { VaultEntryKind } from "../protocol/VaultEntryKind";
import type { VaultNoteText } from "../protocol/VaultNoteText";
import {
  NOTE_EXTENSION_DOT,
  NOTE_SEARCH_LIMIT,
  isExternal,
  nameOf,
  noteDepth,
  noteLinks,
  noteName,
  noteTags,
  noteTitle,
  outline,
  parentOf,
  propertyList,
  parseNote,
  stemOf,
  titleFromStem,
  type NoteLink,
  type NoteProperties,
} from "./noteSyntax";

export * from "./noteSyntax";
export type { VaultEntryKind } from "../protocol/VaultEntryKind";

export type NoteDoc = {
  path: string;
  stem: string;
  folder: string;
  title: string;
  aliases: string[];
  tags: string[];
  links: NoteLink[];
  body: string;
  bodyLine: number;
  properties: NoteProperties;
  generated: boolean;
};

export type VaultIndex = {
  notes: NoteDoc[];
  byPath: Record<string, NoteDoc>;
  byLowerPath: Record<string, string>;
};

export type NoteTarget = { path: string; headingLine: number | undefined } | { title: string };

export function noteTarget(
  index: VaultIndex,
  from: string,
  target: string,
  heading: string | undefined,
  syntax: NoteLink["syntax"],
): NoteTarget | undefined {
  const link: NoteLink = { target, heading, alias: undefined, embed: false, syntax, line: 0, text: "" };
  const path = resolveLink(index, from, link);
  if (path) {
    const body = index.byPath[path]?.body ?? "";
    const found = heading ? outline(body).find((item) => item.text.toLowerCase() === heading.toLowerCase()) : undefined;
    return { path, headingLine: found?.line };
  }
  if (target.trim() === "" || isExternal(target)) return undefined;
  if (/\.[^/]+$/.test(target) && !/\.md$/i.test(target)) return undefined;
  const title = titleFromStem(noteName(target.replace(/\.md$/i, "")));
  return title === "" ? undefined : { title };
}

export type Backlink = { from: string; title: string; line: number; text: string };

export type Outgoing = { path: string; title: string; heading: string | undefined; line: number; text: string };

export type TagCount = { tag: string; count: number };

export type VaultNode = { path: string; name: string; kind: VaultEntryKind; children: VaultNode[] };

export type TreeRow = { node: VaultNode; depth: number };

export type NoteTab = { path: string; pinned: boolean };

export const NO_NOTE_TABS: readonly NoteTab[] = [];

function compareText(left: string, right: string): number {
  if (left === right) return 0;
  return left < right ? -1 : 1;
}

function dedupe(values: readonly string[]): string[] {
  const seen = new Set<string>();
  const result: string[] = [];
  for (const value of values) {
    const key = value.toLowerCase();
    if (key === "" || seen.has(key)) continue;
    seen.add(key);
    result.push(value);
  }
  return result;
}

export function buildVaultIndex(texts: readonly VaultNoteText[]): VaultIndex {
  const notes = texts.map(({ path, text }): NoteDoc => {
    const parsed = parseNote(text);
    const stem = stemOf(path);
    return {
      path,
      stem,
      folder: parentOf(path),
      title: noteTitle(parsed.body) ?? titleFromStem(stem),
      aliases: propertyList(parsed.properties, "aliases"),
      tags: dedupe([...propertyList(parsed.properties, "tags"), ...noteTags(parsed.body)]),
      links: noteLinks(parsed.body),
      body: parsed.body,
      bodyLine: parsed.bodyLine,
      properties: parsed.properties,
      generated: parsed.properties.generated_by !== undefined,
    };
  });
  notes.sort((left, right) => compareText(left.path.toLowerCase(), right.path.toLowerCase()));
  const byPath: Record<string, NoteDoc> = {};
  const byLowerPath: Record<string, string> = {};
  for (const note of notes) {
    byPath[note.path] = note;
    byLowerPath[note.path.toLowerCase()] = note.path;
  }
  return { notes, byPath, byLowerPath };
}

function normalizePath(path: string): string {
  const parts: string[] = [];
  for (const part of path.split("/")) {
    if (part === "" || part === ".") continue;
    if (part === "..") parts.pop();
    else parts.push(part);
  }
  return parts.join("/");
}

function lookup(index: VaultIndex, path: string): string | undefined {
  if (index.byPath[path]) return path;
  return index.byLowerPath[path.toLowerCase()];
}

function noteFolder(index: VaultIndex, from: string): string {
  return index.byPath[from]?.folder ?? parentOf(from);
}

function wikiCandidates(index: VaultIndex, wanted: string): NoteDoc[] {
  const lower = wanted.toLowerCase();
  const byStem = index.notes.filter((note) => note.stem.toLowerCase() === lower);
  if (byStem.length > 0) return byStem;
  return index.notes.filter((note) => note.aliases.some((alias) => alias.toLowerCase() === lower));
}

function closestNote(index: VaultIndex, from: string, candidates: readonly NoteDoc[]): NoteDoc | undefined {
  const folder = noteFolder(index, from);
  return [...candidates].sort((left, right) => {
    const leftFolder = left.folder === folder ? 0 : 1;
    const rightFolder = right.folder === folder ? 0 : 1;
    return (
      leftFolder - rightFolder ||
      noteDepth(left.path) - noteDepth(right.path) ||
      compareText(left.path.toLowerCase(), right.path.toLowerCase())
    );
  })[0];
}

export function resolveLink(index: VaultIndex, from: string, link: NoteLink): string | undefined {
  if (link.target === "") return index.byPath[from] ? from : undefined;
  if (isExternal(link.target)) return undefined;
  const wanted = link.target.trim();
  if (link.syntax === "wiki") {
    const bare = wanted.replace(/\.md$/i, "");
    if (bare.includes("/")) {
      const path = `${normalizePath(bare)}${NOTE_EXTENSION_DOT}`;
      const exact = lookup(index, path);
      if (exact) return exact;
      const ending = `/${path.toLowerCase()}`;
      return index.notes.find((note) => note.path.toLowerCase().endsWith(ending))?.path;
    }
    return closestNote(index, from, wikiCandidates(index, bare))?.path;
  }
  const joined = normalizePath(`${noteFolder(index, from)}/${wanted}`);
  const path = /\.[^/]+$/.test(wanted) ? joined : `${joined}${NOTE_EXTENSION_DOT}`;
  return lookup(index, path);
}

export function backlinks(index: VaultIndex, path: string): Backlink[] {
  const found: Backlink[] = [];
  for (const note of index.notes) {
    if (note.path === path) continue;
    for (const link of note.links) {
      if (resolveLink(index, note.path, link) !== path) continue;
      found.push({ from: note.path, title: note.title, line: link.line, text: link.text });
    }
  }
  return found;
}

export function outgoing(index: VaultIndex, path: string): Outgoing[] {
  const note = index.byPath[path];
  if (!note) return [];
  const found: Outgoing[] = [];
  for (const link of note.links) {
    const target = resolveLink(index, path, link);
    if (!target) continue;
    found.push({
      path: target,
      title: index.byPath[target]?.title ?? noteName(target),
      heading: link.heading,
      line: link.line,
      text: link.text,
    });
  }
  return found;
}

export function vaultTags(index: VaultIndex): TagCount[] {
  const counts = new Map<string, TagCount>();
  for (const note of index.notes) {
    for (const tag of note.tags) {
      const key = tag.toLowerCase();
      const found = counts.get(key);
      if (found) found.count += 1;
      else counts.set(key, { tag, count: 1 });
    }
  }
  return [...counts.values()].sort(
    (left, right) => right.count - left.count || compareText(left.tag.toLowerCase(), right.tag.toLowerCase()),
  );
}

export function hasTag(index: VaultIndex, path: string, tag: string): boolean {
  const note = index.byPath[path];
  if (!note) return false;
  const wanted = tag.toLowerCase();
  return note.tags.some((value) => {
    const lower = value.toLowerCase();
    return lower === wanted || lower.startsWith(`${wanted}/`);
  });
}

export function findNotes(index: VaultIndex, query: string, limit = NOTE_SEARCH_LIMIT): NoteDoc[] {
  const needle = query.trim().toLowerCase();
  if (needle === "") return [];
  const ranked: Array<{ note: NoteDoc; start: number; length: number }> = [];
  for (const note of index.notes) {
    const names = [note.title, note.stem, ...note.aliases].map((name) => name.toLowerCase());
    const matches = names.filter((name) => name.includes(needle));
    if (matches.length === 0) continue;
    ranked.push({
      note,
      start: matches.some((name) => name.startsWith(needle)) ? 0 : 1,
      length: Math.min(...matches.map((name) => name.length)),
    });
  }
  ranked.sort(
    (left, right) =>
      left.start - right.start ||
      left.length - right.length ||
      compareText(left.note.path.toLowerCase(), right.note.path.toLowerCase()),
  );
  return ranked.slice(0, limit).map(({ note }) => note);
}

function sortNodes(nodes: VaultNode[]): void {
  nodes.sort((left, right) => {
    const leftFolder = left.kind === "folder" ? 0 : 1;
    const rightFolder = right.kind === "folder" ? 0 : 1;
    return leftFolder - rightFolder || compareText(left.name.toLowerCase(), right.name.toLowerCase());
  });
  for (const node of nodes) sortNodes(node.children);
}

export function buildVaultTree(entries: readonly VaultEntry[]): VaultNode[] {
  const roots: VaultNode[] = [];
  const known = new Map<string, VaultNode>();
  for (const entry of entries) {
    const node: VaultNode = { path: entry.path, name: nameOf(entry.path), kind: entry.kind, children: [] };
    known.set(entry.path, node);
    const parent = parentOf(entry.path);
    const bucket = parent === "" ? roots : (known.get(parent)?.children ?? roots);
    bucket.push(node);
  }
  sortNodes(roots);
  return roots;
}

function folderHasTag(index: VaultIndex, node: VaultNode, tag: string): boolean {
  if (node.kind === "note") return hasTag(index, node.path, tag);
  return node.children.some((child) => folderHasTag(index, child, tag));
}

export function treeRows(
  tree: readonly VaultNode[],
  expanded: ReadonlySet<string>,
  index: VaultIndex,
  tag: string | undefined,
): TreeRow[] {
  const rows: TreeRow[] = [];
  const visit = (node: VaultNode, depth: number) => {
    if (tag !== undefined) {
      if (node.kind === "attachment") return;
      if (node.kind === "note" && !hasTag(index, node.path, tag)) return;
      if (node.kind === "folder" && !folderHasTag(index, node, tag)) return;
    }
    rows.push({ node, depth });
    if (node.kind !== "folder" || !expanded.has(node.path)) return;
    for (const child of node.children) visit(child, depth + 1);
  };
  for (const node of tree) visit(node, 0);
  return rows;
}

export function parentFolders(path: string): string[] {
  const folders: string[] = [];
  let folder = parentOf(path);
  while (folder !== "") {
    folders.unshift(folder);
    folder = parentOf(folder);
  }
  return folders;
}

export function expandedTo(expanded: ReadonlySet<string>, path: string): Set<string> {
  const next = new Set(expanded);
  for (const folder of parentFolders(path)) next.add(folder);
  return next;
}

export function newEntryFolder(selected: string | undefined, kind: VaultEntryKind | undefined): string {
  if (selected === undefined) return "";
  return kind === "folder" ? selected : parentOf(selected);
}

export function openNoteTab(tabs: readonly NoteTab[], path: string): NoteTab[] {
  if (tabs.some((tab) => tab.path === path)) return [...tabs];
  return [...tabs, { path, pinned: false }];
}

export function pinNoteTab(tabs: readonly NoteTab[], path: string): NoteTab[] {
  return tabs.map((tab) => (tab.path === path ? { ...tab, pinned: true } : tab));
}

export function closeNoteTab(tabs: readonly NoteTab[], path: string): NoteTab[] {
  return tabs.filter((tab) => tab.path !== path);
}
