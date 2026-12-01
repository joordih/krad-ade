import { describe, expect, it } from "vitest";
import type { FileChange } from "../protocol/FileChange";
import { diffCaption, diffWithHeaders, parseDiffText } from "./diff";

const PATCH = `diff --git a/src/a.ts b/src/a.ts
index 1111111..2222222 100644
--- a/src/a.ts
+++ b/src/a.ts
@@ -1,3 +1,4 @@
 one
-two
+TWO
+three
 four
`;

describe("diff parsing", () => {
  it("reads the file and counts its changed lines", () => {
    const parsed = parseDiffText(PATCH);
    expect(parsed?.file.name).toBe("src/a.ts");
    expect(parsed?.lines).toEqual({ added: 2, removed: 1 });
  });

  it("adds the file headers the runtime leaves out", () => {
    const change: FileChange = { path: "src/a.ts", kind: "modified", origin: null };
    const hunk = "@@ -1,3 +1,4 @@\n one\n-two\n+TWO\n+three\n four\n";
    expect(parseDiffText(hunk)).toBeUndefined();
    expect(parseDiffText(diffWithHeaders(hunk, change))?.lines).toEqual({ added: 2, removed: 1 });
    const fresh: FileChange = { path: "src/b.ts", kind: "untracked", origin: null };
    expect(diffWithHeaders(hunk, fresh)).toContain("--- /dev/null\n+++ b/src/b.ts\n@@");
    expect(diffWithHeaders(PATCH, change)).toBe(PATCH);
  });

  it("has nothing to show for an empty diff", () => {
    expect(parseDiffText("")).toBeUndefined();
    expect(parseDiffText("not a diff")).toBeUndefined();
  });

  it("captions a commit diff with the short hash", () => {
    expect(diffCaption("src/a.ts", undefined, 8)).toBe("src/a.ts");
    expect(diffCaption("src/a.ts", "0123456789abcdef", 8)).toBe("01234567 · src/a.ts");
  });
});
