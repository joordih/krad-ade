import { describe, expect, it } from "vitest";
import type { FileMatches } from "../protocol/FileMatches";
import type { FoundLine } from "../protocol/FoundLine";
import type { ProjectMatches } from "../protocol/ProjectMatches";
import type { ReplaceUndo } from "../protocol/ReplaceUndo";
import {
  boundedUndos,
  collapseAll,
  dismissFile,
  emptySearch,
  expandAll,
  fileNameOf,
  fileMatchCount,
  folderOf,
  linePreview,
  planQuestion,
  planReplaceAll,
  planReplaceFile,
  planStillHolds,
  previewText,
  queryKey,
  replacementMessages,
  replacementReport,
  resultSummary,
  searchQuery,
  statusText,
  toggleCollapsed,
  totalMatches,
  undoMessages,
  undoReport,
  UNDO_LIMIT_BYTES,
  utf16Offset,
  utf8Size,
} from "./search";

const line = (text: string, spans: [number, number][] = [[0, text.length]]): FoundLine => ({
  line: 1,
  text,
  matches: spans.map(([start, end]) => ({ start, end })),
});

const file = (path: string, lines: FoundLine[]): FileMatches => ({ path, lines });

const matches = (files: FileMatches[], truncated = false): ProjectMatches => ({ files, truncated });

describe("search state", () => {
  it("starts with a clean query and no results", () => {
    const state = emptySearch();
    expect(state.pattern).toBe("");
    expect(state.matches).toBeUndefined();
    expect(state.collapsed.size).toBe(0);
    expect(statusText(state)).toBeUndefined();
  });

  it("builds a query from the toggles and glob lists", () => {
    const state = { ...emptySearch(), pattern: "  needle  ", caseSensitive: true, wholeWord: true, regex: true, include: "*.rs, src/**", exclude: " target , " };
    expect(searchQuery(state)).toEqual({
      pattern: "needle",
      syntax: "regex",
      case: "sensitive",
      word: "whole_word",
      include: ["*.rs", "src/**"],
      exclude: ["target"],
    });
    expect(searchQuery(emptySearch())).toMatchObject({ syntax: "literal", case: "insensitive", word: "anywhere", include: [], exclude: [] });
  });

  it("tells two queries apart including their globs", () => {
    const query = searchQuery(emptySearch());
    expect(queryKey(query)).toBe(queryKey({ ...query }));
    expect(queryKey(query)).not.toBe(queryKey({ ...query, include: ["src"] }));
    expect(queryKey({ ...query, include: ["a", "b"] })).not.toBe(queryKey({ ...query, include: ["a\u0000b"] }));  });

  it("counts matches per file and in all files", () => {
    const one = file("a", [line("a a", [[0, 1], [2, 3]])]);
    const two = file("b", [line("a"), line("a")]);
    expect(fileMatchCount(one)).toBe(2);
    expect(totalMatches(matches([one, two]))).toBe(4);
    expect(totalMatches(undefined)).toBe(0);
  });

  it("summarizes results and flags a truncated search", () => {
    expect(resultSummary(matches([file("a", [line("aa", [[0, 1], [1, 2]])])]))).toBe("2 results in 1 file");
    expect(resultSummary(matches([file("a", [line("a")]), file("b", [line("a")])]))).toBe("2 results in 2 files");
    expect(resultSummary(matches([file("a", [line("a")])], true))).toBe("1 result in 1 file, more not shown");
    expect(resultSummary(matches([]))).toBe("0 results in 0 files");
  });

  it("shows searching, failures, empty results and the summary", () => {
    expect(statusText({ ...emptySearch(), searching: true })).toBe("Searching…");
    expect(statusText({ ...emptySearch(), failure: "bad regex" })).toBe("bad regex");
    expect(statusText({ ...emptySearch(), matches: matches([]) })).toBe("No results");
    expect(statusText({ ...emptySearch(), matches: matches([file("a", [line("a")])]) })).toBe("1 result in 1 file");
  });

  it("collapses and expands file groups", () => {
    let collapsed = toggleCollapsed(new Set<string>(), "a");
    expect([...collapsed]).toEqual(["a"]);
    collapsed = toggleCollapsed(collapsed, "a");
    expect(collapsed.size).toBe(0);
    expect([...collapseAll([file("a", []), file("b", [])])]).toEqual(["a", "b"]);
    expect(expandAll().size).toBe(0);
  });

  it("dismisses one file group without losing the rest", () => {
    const found = matches([file("a", [line("a")]), file("b", [line("b")])]);
    expect(dismissFile(found, "a")).toEqual(matches([file("b", [line("b")])]));
    expect(dismissFile(found, "missing")).toEqual(found);
  });

  it("splits names from folders on both path styles", () => {
    expect(fileNameOf("/work/src/main.rs")).toBe("main.rs");
    expect(folderOf("/work/src/main.rs")).toBe("/work/src");
    expect(fileNameOf("C:\\work\\main.rs")).toBe("main.rs");
    expect(folderOf("C:\\work\\main.rs")).toBe("C:\\work");
    expect(fileNameOf("main.rs")).toBe("main.rs");
    expect(folderOf("main.rs")).toBe("");
  });
});

describe("replace plans", () => {
  it("counts a whole search before replacing it", () => {
    const found = matches([file("a", [line("a a", [[0, 1], [2, 3]])]), file("b", [line("a")])]);
    expect(planReplaceAll(found)).toEqual({ files: 2, matches: 3 });
    expect(planQuestion({ files: 1, matches: 1 })).toBe("Replace 1 match in 1 file?");
    expect(planQuestion({ files: 2, matches: 3 })).toBe("Replace 3 matches in 2 files?");
  });

  it("refuses a truncated search, an empty search and no search", () => {
    expect(planReplaceAll(matches([file("a", [line("a")])], true))).toBeUndefined();
    expect(planReplaceAll(matches([]))).toBeUndefined();
    expect(planReplaceAll(undefined)).toBeUndefined();
  });

  it("checks that the results did not change before confirming", () => {
    const found = matches([file("a", [line("a")])]);
    expect(planStillHolds({ files: 1, matches: 1 }, found)).toBe(true);
    expect(planStillHolds({ files: 1, matches: 2 }, found)).toBe(false);
    expect(planStillHolds({ files: 1, matches: 1 }, matches([file("a", [line("a")]), file("b", [line("a")])]))).toBe(false);
  });

  it("plans one file alone", () => {
    expect(planReplaceFile(file("a", [line("a a", [[0, 1], [2, 3]])]))).toEqual({ files: 1, matches: 2 });
  });
});

describe("replace reports", () => {
  const redo = (path: string, replaced: number, changed: number, undo: ReplaceUndo | null = { path, before: "a", after: "b" }) => ({
    Ok: { outcome: { replaced, changed_lines: changed }, undo },
  });

  it("adds up replacements, changed lines, failures and undos", () => {
    const report = replacementReport(["a", "b", "c"], [redo("a", 2, 1), redo("b", 0, 0, null), { Err: "not text" }]);
    expect(report).toEqual({
      replaced: 2,
      files: 1,
      changedLines: 1,
      failures: ["c: not text"],
      undos: [{ path: "a", before: "a", after: "b" }],
    });
  });

  it("reports the replacement, the changed lines, the failures and the undo", () => {
    const report = replacementReport(["a"], [redo("a", 2, 3)]);
    expect(replacementMessages(report, true)).toEqual(["Replaced 2 occurrences in 1 file", "3 lines changed since the search were left as they are"]);
    expect(replacementMessages(report, false)).toContain("This replacement is too large to undo; review it with git");
    const failed = replacementReport(["a"], [{ Err: "busy" }]);
    expect(replacementMessages(failed, true)).toEqual(["Replaced 0 occurrences in 0 files", "Could not replace in a: busy"]);
  });

  it("keeps an undo only while it fits the size limit", () => {
    const undo: ReplaceUndo = { path: "a", before: "x", after: "y" };
    expect(boundedUndos([])).toBeUndefined();
    expect(boundedUndos([undo])).toEqual([undo]);
    const huge = { path: "a", before: "x".repeat(UNDO_LIMIT_BYTES + 1), after: "" };
    expect(boundedUndos([huge])).toBeUndefined();
    expect(utf8Size("é😀")).toBe(6);
  });

  it("reports undo outcomes", () => {
    const outcomes = [{ Ok: "restored" }, { Ok: "changed_since" }, { Err: "gone" }] as const;
    const report = undoReport(["a", "b", "c"], outcomes);
    expect(report).toEqual({ restored: 1, changedSince: 1, failures: ["c: gone"] });
    expect(undoMessages(report)).toEqual([
      "Restored 1 file",
      "1 file edited since the replacement were left as they are",
      "Could not restore c: gone",
    ]);
  });
});

describe("line previews", () => {
  it("marks every match and drops the indent", () => {
    const parts = linePreview(line("    let foo = foo;", [[8, 11], [14, 17]]), undefined);
    expect(previewText(parts)).toBe("let foo = foo;");
    expect(parts.filter((part) => part.mark === "found").map((part) => part.text)).toEqual(["foo", "foo"]);
  });

  it("shows the old text beside its replacement", () => {
    const parts = linePreview(line("foo bar", [[0, 3]]), "baz");
    expect(previewText(parts)).toBe("foobaz bar");
    expect(parts).toEqual([
      { text: "foo", mark: "removed" },
      { text: "baz", mark: "inserted" },
      { text: " bar", mark: undefined },
    ]);
    expect(linePreview(line("foo bar", [[0, 3]]), "")).toEqual([
      { text: "foo", mark: "removed" },
      { text: " bar", mark: undefined },
    ]);
  });

  it("converts the protocol's byte offsets to string offsets", () => {
    expect(utf16Offset("é = foo", 5)).toBe(4);
    expect(utf16Offset("😀 needle", 5)).toBe(3);
    expect(utf16Offset("abc", 0)).toBe(0);
    expect(utf16Offset("abc", 99)).toBe(3);
    const parts = linePreview(line("😀 needle", [[5, 11]]), undefined);
    expect(previewText(parts)).toBe("😀 needle");
    expect(parts.find((part) => part.mark === "found")?.text).toBe("needle");
  });

  it("keeps a match that sits inside the indent", () => {
    const parts = linePreview(line("   foo", [[0, 3]]), undefined);
    expect(previewText(parts)).toBe("   foo");
    expect(parts.find((part) => part.mark === "found")?.text).toBe("   ");
  });

  it("cuts a long line however far the next match is", () => {
    const text = `foo${"x".repeat(4 * 240)}foo`;
    const parts = linePreview(line(text, [[0, 3], [text.length - 3, text.length]]), undefined);
    expect(previewText(parts).length).toBeLessThanOrEqual(240);
    expect(parts.filter((part) => part.mark === "found").map((part) => part.text)).toEqual(["foo"]);
  });

  it("keeps context before a far match", () => {
    const text = `${"é".repeat(40)}needle`;
    const start = utf8Size("é".repeat(40));
    const parts = linePreview(line(text, [[start, start + 6]]), undefined);
    expect(previewText(parts).endsWith("needle")).toBe(true);
    expect(previewText(parts).length).toBeLessThan(text.length);
    expect(parts.filter((part) => part.mark === "found")).toHaveLength(1);
  });
});
