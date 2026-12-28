export type ParentFolder = { label: string; path: string };

const POSIX_SEPARATOR = "/";
const WINDOWS_SEPARATOR = "\\";
const WINDOWS_ROOT = /^(?:[A-Za-z]:(?:[\\/]|$)|\\\\[^\\/]+[\\/]+[^\\/]+(?:[\\/]|$))/;
const EXTENDED_DRIVE = /^\\\\[?.]\\(?=[A-Za-z]:(?:[\\/]|$))/;
const EXTENDED_SHARE = /^\\\\[?.]\\UNC\\/i;
const SHARE_START = "\\\\";
const POSIX_SEPARATORS = /\/+/;
const WINDOWS_SEPARATORS = /[\\/]+/;
const DRIVE = /^[a-z]:/;

function windowsRootOf(path: string): string | undefined {
  const found = WINDOWS_ROOT.exec(path)?.[0];
  if (found === undefined) return undefined;
  const root = found.replaceAll(POSIX_SEPARATOR, WINDOWS_SEPARATOR);
  return root.endsWith(WINDOWS_SEPARATOR) ? root : `${root}${WINDOWS_SEPARATOR}`;
}

function rootOf(path: string): string {
  return windowsRootOf(path) ?? (path.startsWith(POSIX_SEPARATOR) ? POSIX_SEPARATOR : "");
}

function separatorOf(path: string): string {
  return WINDOWS_ROOT.test(path) ? WINDOWS_SEPARATOR : POSIX_SEPARATOR;
}

function nativePath(path: string): string {
  return WINDOWS_ROOT.test(path) ? path.replaceAll(POSIX_SEPARATOR, WINDOWS_SEPARATOR) : path;
}

function withoutTrailing(path: string): string {
  const root = rootOf(path);
  let trimmed = nativePath(path);
  const separator = separatorOf(path);
  while (trimmed.length > root.length && trimmed.endsWith(separator)) trimmed = trimmed.slice(0, -1);
  return trimmed;
}

function folderPrefix(folder: string): string {
  const separator = separatorOf(folder);
  const native = nativePath(folder);
  return native.endsWith(separator) ? native : `${native}${separator}`;
}

export function isAbsolutePath(path: string): boolean {
  return rootOf(path) !== "";
}

export function pathKey(path: string): string {
  return nativePath(path).replace(DRIVE, (drive) => drive.toUpperCase());
}

export function segmentsOf(path: string): string[] {
  return path.split(WINDOWS_ROOT.test(path) ? WINDOWS_SEPARATORS : POSIX_SEPARATORS).filter(Boolean);
}

export function isInside(folder: string, path: string): boolean {
  return pathKey(path).startsWith(pathKey(folderPrefix(folder)));
}

export function relativePath(root: string, path: string): string {
  return isInside(root, path) ? path.slice(folderPrefix(root).length) : path;
}

export function baseName(path: string): string {
  const native = nativePath(path);
  return native.slice(native.lastIndexOf(separatorOf(path)) + 1);
}

export function folderLabel(path: string): string {
  const trimmed = withoutTrailing(path);
  return baseName(trimmed) || trimmed || POSIX_SEPARATOR;
}

export function parentOf(path: string): string | undefined {
  const root = rootOf(path);
  const trimmed = withoutTrailing(path);
  if (trimmed === "" || pathKey(folderPrefix(trimmed)) === pathKey(root)) return undefined;
  const cut = trimmed.lastIndexOf(separatorOf(path));
  if (cut < root.length) return root || POSIX_SEPARATOR;
  return trimmed.slice(0, cut);
}

export function parentsOf(path: string): string[] {
  const parents: string[] = [];
  let parent = parentOf(path);
  while (parent !== undefined) {
    parents.push(parent);
    parent = parentOf(parent);
  }
  return parents;
}

export function parentFolders(path: string): ParentFolder[] {
  return parentsOf(path).map((parent) => ({ label: folderLabel(parent), path: parent }));
}

export function joinPath(folder: string, path: string): string {
  return nativePath(`${folderPrefix(folder)}${path}`);
}

function withoutExtendedPrefix(path: string): string {
  return path.replace(EXTENDED_DRIVE, "").replace(EXTENDED_SHARE, () => SHARE_START);
}

export function normalizePath(written: string): string {
  const path = withoutExtendedPrefix(written);
  const root = rootOf(path);
  const parts: string[] = [];
  for (const segment of nativePath(path).slice(root.length).split(separatorOf(path))) {
    if (segment === "" || segment === ".") continue;
    if (segment !== "..") parts.push(segment);
    else if (parts.length > 0 && parts.at(-1) !== "..") parts.pop();
    else if (root === "") parts.push(segment);
  }
  const joined = `${root}${parts.join(separatorOf(path))}`;
  return joined === "" ? "." : joined;
}

export function canMoveInto(source: string, target: string): boolean {
  if (pathKey(source) === pathKey(target)) return false;
  const parent = parentOf(source);
  if (parent === undefined || pathKey(parent) === pathKey(withoutTrailing(target))) return false;
  return !isInside(source, target);
}
