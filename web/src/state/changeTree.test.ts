import { describe, expect, it } from "vitest";
import type { FileChange } from "../protocol/FileChange";
import {
  changeTree,
  collapseAll,
  folderFiles,
  folderKeys,
  readLayout,
  treeRows,
  writeLayout,
} from "./changeTree";

function change(path: string): FileChange {
  return { path, kind: "modified", origin: null };
}

const CHANGES = [
  change("src/ui/App.tsx"),
  change("src/ui/side/Panel.tsx"),
  change("src/state/git.ts"),
  change("README.md"),
];

describe("change tree", () => {
  it("groups files into folders, folders first like the desktop", () => {
    const tree = changeTree(CHANGES);
    expect(tree.children.map((node) => node.name)).toEqual(["README.md", "src"]);
    const src = tree.children[1];
    expect(src?.kind).toBe("folder");
    if (src?.kind !== "folder") return;
    expect(src.children.map((node) => node.name)).toEqual(["state", "ui"]);
  });

  it("compacts a chain of single folders", () => {
    const tree = changeTree([change("src/ui/App.tsx")]);
    const src = tree.children[0];
    expect(src?.kind).toBe("folder");
    if (src?.kind !== "folder") return;
    expect(src.name).toBe("src/ui");
    expect(src.children[0]?.name).toBe("App.tsx");
  });

  it("lists the files of a folder for discard", () => {
    const src = changeTree(CHANGES).children.find((node) => node.name === "src");
    expect(src?.kind).toBe("folder");
    if (src?.kind !== "folder") return;
    expect(folderFiles(src).map((file) => file.path)).toEqual([
      "src/state/git.ts",
      "src/ui/App.tsx",
      "src/ui/side/Panel.tsx",
    ]);
  });

  it("starts every folder collapsed and unfolds only expanded ones", () => {
    const tree = changeTree(CHANGES);
    const keys = folderKeys(tree);
    expect(keys.length).toBeGreaterThan(0);
    expect(treeRows(tree, new Set())).toHaveLength(2);
    const src = tree.children[1]!;
    expect(src.kind).toBe("folder");
    if (src.kind !== "folder") return;
    const rows = treeRows(tree, new Set([src.key]));
    expect(rows.map((row) => row.node.name)).toEqual(["README.md", "src", "state", "ui"]);
    expect(rows.map((row) => row.depth)).toEqual([0, 0, 1, 1]);
  });

  it("collapses everything at once", () => {
    const expanded = new Set(["folder:a", "folder:b"]);
    expect(collapseAll(expanded).size).toBe(0);
    expect(collapseAll(new Set())).toEqual(new Set());
  });

  it("keeps the chosen layout for the browser", () => {
    const store = new Map<string, string>();
    const storage = {
      getItem: (key: string) => store.get(key) ?? null,
      setItem: (key: string, value: string) => store.set(key, value),
    };
    expect(readLayout(storage)).toBe("list");
    writeLayout(storage, "tree");
    expect(readLayout(storage)).toBe("tree");
  });
});
