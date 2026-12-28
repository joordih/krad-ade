import { describe, expect, it } from "vitest";
import {
  baseName,
  canMoveInto,
  folderLabel,
  isAbsolutePath,
  isInside,
  joinPath,
  normalizePath,
  parentOf,
  parentsOf,
  pathKey,
  relativePath,
  segmentsOf,
} from "./paths";

describe("paths of a Windows runtime", () => {
  it("names a file and its folders", () => {
    expect(baseName("C:\\work\\app\\main.rs")).toBe("main.rs");
    expect(folderLabel("C:\\work\\app\\")).toBe("app");
    expect(folderLabel("C:\\")).toBe("C:\\");
    expect(segmentsOf("C:\\work/app")).toEqual(["C:", "work", "app"]);
  });

  it("stops at the drive or the share when going up", () => {
    expect(parentsOf("C:\\work\\app")).toEqual(["C:\\work", "C:\\"]);
    expect(parentsOf("\\\\wsl.localhost\\Ubuntu\\home\\me")).toEqual([
      "\\\\wsl.localhost\\Ubuntu\\home",
      "\\\\wsl.localhost\\Ubuntu\\",
    ]);
    expect(parentOf("C:\\")).toBeUndefined();
    expect(parentOf("\\\\wsl.localhost\\Ubuntu")).toBeUndefined();
  });

  it("joins git's paths with the separator of the folder", () => {
    expect(joinPath("C:/work", "src/main.rs")).toBe("C:\\work\\src\\main.rs");
    expect(joinPath("C:\\", "work")).toBe("C:\\work");
    expect(relativePath("C:\\work", "C:\\work\\src\\main.rs")).toBe("src\\main.rs");
    expect(relativePath("C:\\work", "C:\\workshop\\main.rs")).toBe("C:\\workshop\\main.rs");
  });

  it("compares the same place written in two ways", () => {
    expect(pathKey("c:/work/src")).toBe("C:\\work\\src");
    expect(isInside("c:/work", "C:\\work\\src")).toBe(true);
    expect(isAbsolutePath("C:/work")).toBe(true);
    expect(isAbsolutePath("src\\main.rs")).toBe(false);
  });

  it("resolves dots without leaving the drive", () => {
    expect(normalizePath("C:\\work\\src\\..\\main.rs")).toBe("C:\\work\\main.rs");
    expect(normalizePath("C:\\..\\main.rs")).toBe("C:\\main.rs");
    expect(normalizePath("\\\\wsl.localhost\\Ubuntu\\..\\main.rs")).toBe("\\\\wsl.localhost\\Ubuntu\\main.rs");
  });

  it("drops the extended prefix", () => {
    expect(normalizePath("\\\\?\\C:\\work\\main.rs")).toBe("C:\\work\\main.rs");
    expect(normalizePath("\\\\?\\UNC\\wsl.localhost\\Ubuntu\\home")).toBe("\\\\wsl.localhost\\Ubuntu\\home");
    expect(normalizePath("\\\\server\\share\\main.rs")).toBe("\\\\server\\share\\main.rs");
  });

  it("refuses moves into the same folder or below the moved one", () => {
    expect(canMoveInto("C:\\work\\a", "C:\\work")).toBe(false);
    expect(canMoveInto("C:\\work\\a", "C:\\work\\a\\b")).toBe(false);
    expect(canMoveInto("C:\\", "C:\\work")).toBe(false);
    expect(canMoveInto("C:\\work\\a", "C:\\work\\b")).toBe(true);
  });
});

describe("paths of a Linux or macOS runtime", () => {
  it("keeps a backslash as part of a name", () => {
    expect(baseName("/r/a\\b.txt")).toBe("a\\b.txt");
    expect(parentOf("/r/a\\b.txt")).toBe("/r");
    expect(joinPath("/r", "a\\b.txt")).toBe("/r/a\\b.txt");
    expect(pathKey("/r/a\\b.txt")).toBe("/r/a\\b.txt");
  });

  it("goes up to the root", () => {
    expect(parentsOf("/home/me/app")).toEqual(["/home/me", "/home", "/"]);
    expect(parentOf("/")).toBeUndefined();
    expect(folderLabel("/")).toBe("/");
    expect(isInside("/", "/home")).toBe(true);
  });
});
