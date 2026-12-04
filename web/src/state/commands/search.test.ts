import { describe, expect, it } from "vitest";
import type { FileMatches } from "../../protocol/FileMatches";
import type { ProjectQuery } from "../../protocol/ProjectQuery";
import type { ReplaceUndo } from "../../protocol/ReplaceUndo";
import { replaceFilesCommand, SEARCH_LIMIT, searchFilesCommand, undoReplaceCommand } from "./search";

const query: ProjectQuery = {
  pattern: "needle",
  syntax: "literal",
  case: "insensitive",
  word: "anywhere",
  include: ["src/**"],
  exclude: ["target"],
};

const file: FileMatches = {
  path: "/work/src/main.rs",
  lines: [{ line: 4, text: "needle", matches: [{ start: 0, end: 6 }] }],
};

const undo: ReplaceUndo = { path: "/work/src/main.rs", before: "needle", after: "pin" };

describe("the search commands", () => {
  it("asks the file area to search the group's folder", () => {
    expect(searchFilesCommand("host", "/work", query)).toEqual({
      area: "file",
      environment: "host",
      ask: { verb: "search", root: "/work", query, limit: SEARCH_LIMIT },
    });
    expect(searchFilesCommand("host", "/work", query, 10)).toMatchObject({ ask: { limit: 10 } });
  });

  it("asks the file area to replace found files", () => {
    expect(replaceFilesCommand("host", [file], "pin")).toEqual({
      area: "file",
      environment: "host",
      ask: { verb: "replace", files: [file], replacement: "pin" },
    });
  });

  it("asks the file area to undo a replacement", () => {
    expect(undoReplaceCommand("host", [undo])).toEqual({
      area: "file",
      environment: "host",
      ask: { verb: "undo_replace", undos: [undo] },
    });
  });
});
