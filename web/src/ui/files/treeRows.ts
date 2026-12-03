import type { DirEntry } from "../../protocol/DirEntry";

export type TreeRow = { entry: DirEntry; depth: number; expanded: boolean; label?: string };

export type ParentFolder = { label: string; path: string };

const MAX_TREE_DEPTH = 64;
const PATH_SEPARATOR = "/";
const TRAILING_SEPARATORS = /\/+$/;
const MIN_GUTTER_DIGITS = 2;
const PACKAGE_SEPARATOR = ".";
const SOURCE_FOLDER = "src";
const PACKAGE_SOURCES: ReadonlySet<string> = new Set(["java", "kotlin", "scala", "groovy"]);

function segmentsOf(path: string): string[] {
  return path.replace(TRAILING_SEPARATORS, "").split(PATH_SEPARATOR).filter(Boolean);
}

function onlyFolder(entries: readonly DirEntry[] | undefined): DirEntry | undefined {
  if (!entries || entries.length !== 1) return undefined;
  const only = entries[0];
  return only?.kind === "directory" ? only : undefined;
}

export function inPackageFolder(path: string, sources: ReadonlySet<string> = PACKAGE_SOURCES): boolean {
  const parts = segmentsOf(path);
  for (let index = 2; index < parts.length - 1; index += 1) {
    const name = parts[index];
    if (name && sources.has(name) && parts[index - 2] === SOURCE_FOLDER) return true;
  }
  return false;
}

export function compactedFolder(
  entry: DirEntry,
  listing: (dir: string) => DirEntry[] | undefined,
  sources: ReadonlySet<string> = PACKAGE_SOURCES,
): { entry: DirEntry; label?: string; chain: string[] } {
  if (entry.kind !== "directory" || !inPackageFolder(entry.path, sources)) {
    return { entry, chain: [entry.path] };
  }
  const names = [entry.name];
  const chain = [entry.path];
  let current = entry;
  while (chain.length < MAX_TREE_DEPTH) {
    const next = onlyFolder(listing(current.path));
    if (!next || chain.includes(next.path)) break;
    names.push(next.name);
    chain.push(next.path);
    current = next;
  }
  return names.length > 1 ? { entry: current, label: names.join(PACKAGE_SEPARATOR), chain } : { entry, chain };
}

export function treeRows(
  root: string,
  listing: (dir: string) => DirEntry[] | undefined,
  expanded: ReadonlySet<string>,
  sources: ReadonlySet<string> = PACKAGE_SOURCES,
): TreeRow[] {
  const rows: TreeRow[] = [];
  const seen = new Set<string>();
  const walk = (dir: string, depth: number): void => {
    if (depth > MAX_TREE_DEPTH || seen.has(dir)) return;
    seen.add(dir);
    for (const child of listing(dir) ?? []) {
      const compact = compactedFolder(child, listing, sources);
      const open = child.kind === "directory" && compact.chain.some((path) => expanded.has(path));
      rows.push({ entry: compact.entry, depth, expanded: open, label: compact.label });
      if (open) walk(compact.entry.path, depth + 1);
    }
  };
  walk(root, 0);
  return rows;
}

export function packageLoads(
  dirs: readonly string[],
  listing: (dir: string) => DirEntry[] | undefined,
  sources: ReadonlySet<string> = PACKAGE_SOURCES,
): string[] {
  const loads = new Set<string>();
  for (const dir of dirs) {
    const entries = listing(dir) ?? [];
    const only = onlyFolder(entries)?.path;
    for (const entry of entries) {
      if (entry.kind !== "directory" || listing(entry.path) !== undefined) continue;
      const packageRoot = !inPackageFolder(dir, sources) && inPackageFolder(entry.path, sources);
      if (withinSourceRoot(entry.path) || packageRoot || (only === entry.path && inPackageFolder(entry.path, sources))) {
        loads.add(entry.path);
      }
    }
  }
  return [...loads];
}

function withinSourceRoot(path: string): boolean {
  const parts = segmentsOf(path);
  const source = parts.lastIndexOf(SOURCE_FOLDER);
  return source >= 0 && parts.length - source - 1 <= 2;
}

export function relativePath(root: string, path: string): string {
  const prefix = root.endsWith(PATH_SEPARATOR) ? root : `${root}${PATH_SEPARATOR}`;
  return path.startsWith(prefix) ? path.slice(prefix.length) : path;
}

export function baseName(path: string): string {
  return path.slice(path.lastIndexOf(PATH_SEPARATOR) + 1);
}

export function folderLabel(path: string): string {
  return baseName(path.replace(TRAILING_SEPARATORS, "")) || PATH_SEPARATOR;
}

export function parentOf(path: string): string | undefined {
  const trimmed = path.replace(TRAILING_SEPARATORS, "");
  if (trimmed === "" || trimmed === PATH_SEPARATOR) return undefined;
  const cut = trimmed.lastIndexOf(PATH_SEPARATOR);
  return cut <= 0 ? PATH_SEPARATOR : trimmed.slice(0, cut);
}

export function parentFolders(path: string): ParentFolder[] {
  const parents: ParentFolder[] = [];
  let parent = parentOf(path);
  while (parent) {
    parents.push({ label: folderLabel(parent), path: parent });
    parent = parentOf(parent);
  }
  return parents;
}

export function joinPath(dir: string, name: string): string {
  return dir.endsWith(PATH_SEPARATOR) ? `${dir}${name}` : `${dir}${PATH_SEPARATOR}${name}`;
}

export function canMoveInto(source: string, target: string): boolean {
  if (source === target || source === PATH_SEPARATOR) return false;
  if (parentOf(source) === target) return false;
  return !target.startsWith(`${source}${PATH_SEPARATOR}`);
}

export function entryNameError(name: string): string | undefined {
  const trimmed = name.trim();
  if (trimmed === "") return "Enter a name.";
  if (trimmed === "." || trimmed === "..") return "That name is reserved.";
  if (trimmed.includes(PATH_SEPARATOR) || trimmed.includes("\\")) return "Names cannot contain a slash.";
  return undefined;
}

export function gutterDigits(lines: number): number {
  return Math.max(String(Math.max(Math.floor(lines), 0)).length, MIN_GUTTER_DIGITS);
}

export function toggled(expanded: ReadonlySet<string>, path: string): ReadonlySet<string> {
  const next = new Set(expanded);
  if (next.has(path)) next.delete(path);
  else next.add(path);
  return next;
}

export function openFolders(root: string, expanded: ReadonlySet<string>): string[] {
  return [...new Set([root, ...expanded])];
}
