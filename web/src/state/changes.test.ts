import { describe, expect, it } from "vitest";
import type { FilePatch } from "../protocol/FilePatch";
import type { Hunk } from "../protocol/Hunk";
import {
  canReview,
  canRevertFile,
  canRevertHunk,
  changesNote,
  changesOf,
  changesSummary,
  fileFingerprints,
  fileReviewed,
  hunkLabel,
  hunkRows,
  patchLines,
  reviewedFiles,
  sessionChangesKey,
  splitHunkRows,
  textHunks,
} from "./changes";

const hunk: Hunk = {
  old_start: 3,
  new_start: 3,
  fingerprint: 11,
  lines: [
    { kind: "context", text: "one", newline: true },
    { kind: "removed", text: "two", newline: true },
    { kind: "added", text: "TWO", newline: false },
    { kind: "context", text: "three", newline: true },
  ],
};

function patch(overrides: Partial<FilePatch> = {}): FilePatch {
  return {
    path: "src/a.ts",
    status: "modified",
    old_id: null,
    new_id: null,
    body: { body: "text", of: [hunk] },
    fingerprint: 1,
    ...overrides,
  };
}

describe("session changes", () => {
  it("keys reads by environment and session", () => {
    expect(sessionChangesKey("main", 2)).toBe("main/2");
    expect(sessionChangesKey("main", 2)).not.toBe(sessionChangesKey("main", 3));
  });

  it("counts the changed lines of a patch", () => {
    expect(patchLines(patch())).toEqual({ added: 1, removed: 1 });
    expect(patchLines(patch({ body: { body: "binary" } }))).toEqual({ added: 0, removed: 0 });
  });

  it("reports review state per hunk and per file", () => {
    const file = patch();
    expect(fileFingerprints(file)).toEqual([11]);
    expect(fileReviewed(file, [])).toBe(false);
    expect(fileReviewed(file, [11])).toBe(true);
    expect(
      reviewedFiles(
        [file, patch({ path: "src/b.ts", body: { body: "text", of: [{ ...hunk, fingerprint: 12 }] } })],
        [11],
      ),
    ).toBe(1);
    expect(changesSummary([file], [11])).toBe("1 file · 1 reviewed");
    expect(changesSummary([file, file], [])).toBe("2 files · 0 reviewed");
  });

  it("lists the hunk rows with old and new line numbers", () => {
    expect(hunkRows(hunk).map((row) => `${row.old ?? "-"}/${row.new ?? "-"} ${row.kind}`)).toEqual([
      "3/3 context",
      "4/- removed",
      "-/4 added",
      "5/5 context",
    ]);
    expect(hunkRows(hunk)[2]?.newline).toBe(false);
    expect(hunkLabel(hunk)).toBe("Lines 3");
  });

  it("pairs removed lines with added ones for the side by side view", () => {
    const pairs = splitHunkRows(hunk);
    expect(pairs).toHaveLength(3);
    expect(pairs[0]?.left?.kind).toBe("context");
    expect(pairs[0]?.right).toBe(pairs[0]?.left);
    expect(pairs[1]?.left?.kind).toBe("removed");
    expect(pairs[1]?.right?.kind).toBe("added");
    expect(pairs[2]?.left?.kind).toBe("context");
  });

  it("explains the files that cannot be shown as text", () => {
    expect(changesNote(patch())).toBeUndefined();
    expect(changesNote(patch({ body: { body: "binary" } }))).toBe(
      "This file is not text, so only the whole file can be reverted.",
    );
    expect(changesNote(patch({ body: { body: "submodule" } }))).toBe(
      "This is a submodule; review it in its own repository.",
    );
    expect(changesNote(patch({ body: { body: "renamed", of: { from: "old.ts" } } }))).toBe(
      "This file was renamed; review and revert it with git.",
    );
    expect(canReview(patch())).toBe(true);
    expect(canReview(patch({ body: { body: "binary" } }))).toBe(false);
    expect(canRevertFile(patch())).toBe(true);
    expect(canRevertFile(patch({ body: { body: "renamed", of: { from: "old.ts" } } }))).toBe(false);
    expect(canRevertHunk(patch(), hunk)).toBe(true);
    expect(canRevertHunk(patch({ body: { body: "binary" } }), hunk)).toBe(false);
  });

  it("reads only the files of a ready read", () => {
    expect(changesOf(undefined)).toEqual([]);
    expect(changesOf({ read: "no_repository" })).toEqual([]);
    expect(changesOf({ read: "failed", message: "no" })).toEqual([]);
    expect(changesOf({ read: "ready", repo: "/r", files: [patch()] })).toHaveLength(1);
    expect(textHunks(patch())).toEqual([hunk]);
  });
});
