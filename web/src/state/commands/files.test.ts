import { describe, expect, it } from "vitest";
import {
  createFileCommand,
  createFolderCommand,
  deleteFileCommand,
  indexFilesCommand,
  listFolderCommand,
  MAX_READ_BYTES,
  moveFileCommand,
  readFileCommand,
  renameFileCommand,
  unwatchFolderCommand,
  watchFolderCommand,
} from "./files";

describe("file commands", () => {
  it("names the environment and the ask verb on every request", () => {
    expect(listFolderCommand("main", "/r")).toEqual({
      area: "file",
      environment: "main",
      ask: { verb: "list", dir: "/r" },
    });
    expect(watchFolderCommand("main", "/r")).toEqual({
      area: "file",
      environment: "main",
      ask: { verb: "watch", dir: "/r" },
    });
    expect(unwatchFolderCommand("main", "/r")).toEqual({
      area: "file",
      environment: "main",
      ask: { verb: "unwatch", dir: "/r" },
    });
    expect(indexFilesCommand("main", "/r")).toEqual({
      area: "file",
      environment: "main",
      ask: { verb: "index", root: "/r" },
    });
  });

  it("reads from the start, capped by the runtime's byte limit and truncating", () => {
    expect(readFileCommand("main", "/r/src/main.rs")).toEqual({
      area: "file",
      environment: "main",
      ask: {
        verb: "read",
        path: "/r/src/main.rs",
        from: 0,
        limit: MAX_READ_BYTES,
        over: "truncate",
      },
    });
  });

  it("creates, renames, moves and deletes entries", () => {
    expect(createFileCommand("main", "/r/src", "main.rs")).toEqual({
      area: "file",
      environment: "main",
      ask: { verb: "create_file", dir: "/r/src", name: "main.rs" },
    });
    expect(createFolderCommand("main", "/r", "docs")).toEqual({
      area: "file",
      environment: "main",
      ask: { verb: "create_dir", dir: "/r", name: "docs" },
    });
    expect(renameFileCommand("main", "/r/src/main.rs", "lib.rs")).toEqual({
      area: "file",
      environment: "main",
      ask: { verb: "rename", path: "/r/src/main.rs", name: "lib.rs" },
    });
    expect(moveFileCommand("main", "/r/src/lib.rs", "/r/tests")).toEqual({
      area: "file",
      environment: "main",
      ask: { verb: "move", path: "/r/src/lib.rs", into: "/r/tests" },
    });
    expect(deleteFileCommand("main", "/r/src/lib.rs")).toEqual({
      area: "file",
      environment: "main",
      ask: { verb: "delete", path: "/r/src/lib.rs" },
    });
  });
});
