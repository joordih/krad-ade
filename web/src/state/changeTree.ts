import type { FileChange } from "../protocol/FileChange";

export type FileNode = { kind: "file"; key: string; name: string; change: FileChange };
export type FolderNode = {
  kind: "folder";
  key: string;
  name: string;
  path: string;
  children: TreeNode[];
};
export type TreeNode = FileNode | FolderNode;

export type TreeRow = { node: TreeNode; depth: number };
export type ChangeLayout = "list" | "tree";

const STORAGE_KEY = "krad-web-changes-layout";
const PATH_SEPARATOR = "/";
const JOIN = "/";
const FILE_PREFIX = "file:";
const FOLDER_PREFIX = "folder:";

type MutableFolder = Omit<FolderNode, "children"> & { children: MutableFolder[]; files: FileNode[] };

function folderNode(path: string, name: string): MutableFolder {
  return { kind: "folder", key: `${FOLDER_PREFIX}${path}`, name, path, children: [], files: [] };
}

function insert(root: MutableFolder, change: FileChange): void {
  const segments = change.path.split(PATH_SEPARATOR);
  const name = segments.pop() ?? change.path;
  let folder = root;
  let path = "";
  for (const segment of segments) {
    path = path ? `${path}${JOIN}${segment}` : segment;
    let child = folder.children.find((known) => known.path === path);
    if (!child) {
      child = folderNode(path, segment);
      folder.children.push(child);
    }
    folder = child;
  }
  folder.files.push({ kind: "file", key: `${FILE_PREFIX}${change.path}`, name, change });
}

function compact(folder: MutableFolder): FolderNode {
  let current = folder;
  let name = folder.name;
  while (current.files.length === 0 && current.children.length === 1) {
    const child = current.children[0]!;
    name = `${name}${JOIN}${child.name}`;
    current = child;
  }
  const children: TreeNode[] = [
    ...current.children.map(compact),
    ...current.files,
  ].sort((left, right) => left.name.localeCompare(right.name));
  return { kind: "folder", key: folder.key, name, path: current.path, children };
}

export function changeTree(changes: readonly FileChange[]): FolderNode {
  const root = folderNode("", "");
  for (const change of changes) insert(root, change);
  const children = [...root.children.map(compact), ...root.files].sort((left, right) =>
    left.name.localeCompare(right.name),
  );
  return { kind: "folder", key: root.key, name: root.name, path: root.path, children };
}

export function folderFiles(node: FolderNode): FileChange[] {
  return node.children.flatMap((child) =>
    child.kind === "folder" ? folderFiles(child) : [child.change],
  );
}

export function folderKeys(node: FolderNode): string[] {
  return node.children.flatMap((child) =>
    child.kind === "folder" ? [child.key, ...folderKeys(child)] : [],
  );
}

export function treeRows(node: FolderNode, expanded: ReadonlySet<string>, depth = 0): TreeRow[] {
  return node.children.flatMap((child) => {
    if (child.kind === "file") return [{ node: child, depth }];
    const row = { node: child, depth };
    return expanded.has(child.key) ? [row, ...treeRows(child, expanded, depth + 1)] : [row];
  });
}

export function collapseAll(expanded: ReadonlySet<string>): ReadonlySet<string> {
  return expanded.size === 0 ? expanded : new Set<string>();
}

export function readLayout(storage: Pick<Storage, "getItem">): ChangeLayout {
  return storage.getItem(STORAGE_KEY) === "tree" ? "tree" : "list";
}

export function writeLayout(storage: Pick<Storage, "setItem">, layout: ChangeLayout): void {
  storage.setItem(STORAGE_KEY, layout);
}
