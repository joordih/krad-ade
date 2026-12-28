import { describe, expect, it } from "vitest";
import type { DirEntry } from "../../protocol/DirEntry";
import { baseName, canMoveInto, folderLabel, joinPath, parentFolders, relativePath } from "../../state/paths";
import { entryNameError, gutterDigits, inPackageFolder, openFolders, packageLoads, toggled, treeRows } from "./treeRows";

function entry(path: string, kind: DirEntry["kind"] = "file"): DirEntry {
  return { name: path.slice(path.lastIndexOf("/") + 1), path, kind };
}

describe("the file tree", () => {
  it("opens expanded folders right below their row and guards against loops", () => {
    const listings: Record<string, DirEntry[]> = {
      "/r": [entry("/r/src", "directory"), entry("/r/README.md")],
      "/r/src": [entry("/r/src/main.rs"), entry("/r/src/lib.rs")],
    };
    const listing = (dir: string) => listings[dir];
    expect(treeRows("/r", listing, new Set()).map((row) => row.entry.name)).toEqual(["src", "README.md"]);
    const rows = treeRows("/r", listing, new Set(["/r/src"]));
    expect(rows.map((row) => [row.entry.name, row.depth, row.expanded])).toEqual([
      ["src", 0, true],
      ["main.rs", 1, false],
      ["lib.rs", 1, false],
      ["README.md", 0, false],
    ]);
    expect(treeRows("/r", () => [entry("/r", "directory")], new Set(["/r"]))).toHaveLength(1);
  });

  it("shows paths below the root without their prefix", () => {
    expect(relativePath("/r", "/r/src/main.rs")).toBe("src/main.rs");
    expect(relativePath("/r/", "/r/src/main.rs")).toBe("src/main.rs");
    expect(relativePath("/r", "/other/main.rs")).toBe("/other/main.rs");
    expect(baseName("/r/src/main.rs")).toBe("main.rs");
    expect(baseName("LICENSE")).toBe("LICENSE");
  });

  it("counts gutter digits like the desktop", () => {
    expect(gutterDigits(7)).toBe(2);
    expect(gutterDigits(999)).toBe(3);
    expect(gutterDigits(12000)).toBe(5);
  });

  it("toggles a folder and lists the root with every open folder once", () => {
    const open = toggled(new Set(), "/r/src");
    expect([...open]).toEqual(["/r/src"]);
    expect([...toggled(open, "/r/src")]).toEqual([]);
    expect(openFolders("/r", new Set(["/r/src", "/r"]))).toEqual(["/r", "/r/src"]);
  });

  it("names a folder by its last part, and the disk root by a slash", () => {
    expect(folderLabel("/home/me/krad-ade")).toBe("krad-ade");
    expect(folderLabel("/home/me/krad-ade/")).toBe("krad-ade");
    expect(folderLabel("/")).toBe("/");
  });

  it("folds a package chain into one row like the desktop", () => {
    const dir = (path: string) => entry(path, "directory");
    const file = (path: string) => entry(path);
    const root = "/r/src/main/java";
    const dev = `${root}/dev`;
    const neuralabs = `${dev}/neuralabs`;
    const listings: Record<string, DirEntry[]> = {
      [root]: [dir(dev)],
      [dev]: [dir(neuralabs)],
      [neuralabs]: [dir(`${neuralabs}/crypto`), file(`${neuralabs}/Main.java`)],
    };
    const listing = (path: string) => listings[path];
    const rows = treeRows(root, listing, new Set([neuralabs]));
    expect(rows.map((row) => [row.label ?? row.entry.name, row.entry.path, row.depth, row.expanded])).toEqual([
      ["dev.neuralabs", neuralabs, 0, true],
      ["crypto", `${neuralabs}/crypto`, 1, false],
      ["Main.java", `${neuralabs}/Main.java`, 1, false],
    ]);
    expect(treeRows(root, listing, new Set(), new Set()).map((row) => row.entry.name)).toEqual(["dev"]);
    expect(treeRows(root, listing, new Set([dev])).map((row) => row.label ?? row.entry.name)).toEqual([
      "dev.neuralabs",
      "crypto",
      "Main.java",
    ]);
  });

  it("folds a package only below src and only for source folders", () => {
    expect(inPackageFolder("/p/loader/src/main/java/dev")).toBe(true);
    expect(inPackageFolder("/p/src/test/java/dev/neuralabs")).toBe(true);
    expect(inPackageFolder("/p/src/main/java")).toBe(false);
    expect(inPackageFolder("/p/docs/java/dev")).toBe(false);
    expect(inPackageFolder("/p/src/main/kotlin/dev")).toBe(true);
    expect(inPackageFolder("/p/src/main/rust/dev")).toBe(false);
  });

  it("loads the folders needed to see a package chain", () => {
    const dir = (path: string) => entry(path, "directory");
    const first: Record<string, DirEntry[]> = { "/r": [dir("/r/src")] };
    const second: Record<string, DirEntry[]> = { ...first, "/r/src": [dir("/r/src/main")] };
    const third: Record<string, DirEntry[]> = { ...second, "/r/src/main": [dir("/r/src/main/java")] };
    expect(packageLoads(["/r"], (path) => first[path])).toEqual(["/r/src"]);
    expect(packageLoads(["/r", "/r/src"], (path) => second[path])).toEqual(["/r/src/main"]);
    expect(packageLoads(["/r", "/r/src", "/r/src/main"], (path) => third[path])).toEqual(["/r/src/main/java"]);
  });

  it("walks parent folders and joins names without breaking the disk root", () => {
    expect(parentFolders("/Users/ana/project")).toEqual([
      { label: "ana", path: "/Users/ana" },
      { label: "Users", path: "/Users" },
      { label: "/", path: "/" },
    ]);
    expect(parentFolders("/")).toEqual([]);
    expect(joinPath("/r", "src")).toBe("/r/src");
    expect(joinPath("/", "src")).toBe("/src");
    expect(joinPath("/r/", "src")).toBe("/r/src");
  });

  it("allows a move only into another folder that is not inside the source", () => {
    expect(canMoveInto("/r/src/main.rs", "/r/tests")).toBe(true);
    expect(canMoveInto("/r/src", "/r/tests")).toBe(true);
    expect(canMoveInto("/r/src", "/r/src")).toBe(false);
    expect(canMoveInto("/r/src/main.rs", "/r/src")).toBe(false);
    expect(canMoveInto("/r/src", "/r/src/nested")).toBe(false);
    expect(canMoveInto("/", "/r")).toBe(false);
  });

  it("rejects names that cannot be a single entry", () => {
    expect(entryNameError("main.rs")).toBeUndefined();
    expect(entryNameError(" notes ")).toBeUndefined();
    expect(entryNameError("  ")).toBe("Enter a name.");
    expect(entryNameError("..")).toBe("That name is reserved.");
    expect(entryNameError("src/main.rs")).toBe("Names cannot contain a slash.");
  });
});
