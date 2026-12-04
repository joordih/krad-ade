import { parsePatchFiles } from "@pierre/diffs";
import { describe, expect, it } from "vitest";
import { blockAt, revertBlocks, revertedBlock } from "./revert";

const PATCH = `--- a/a.txt
+++ b/a.txt
@@ -1,4 +1,4 @@
 one
-two
+TWO
 three
-four
+FOUR
`;

function file() {
  return parsePatchFiles(PATCH)[0]!.files[0]!;
}

const CURRENT = "one\nTWO\nthree\nFOUR\n";

describe("diff block revert", () => {
  it("finds one block per run of changed lines", () => {
    const blocks = revertBlocks(file());
    expect(blocks.map((block) => [block.deletionStart, block.additionStart])).toEqual([
      [2, 2],
      [4, 4],
    ]);
    expect(blocks[0]?.removed).toEqual(["two"]);
    expect(blocks[0]?.added).toEqual(["TWO"]);
  });

  it("reverts the removed lines of one block and keeps the rest", () => {
    const blocks = revertBlocks(file());
    expect(revertedBlock(blocks[1]!, CURRENT)).toBe("one\nTWO\nthree\nfour\n");
    expect(revertedBlock(blocks[0]!, CURRENT)).toBe("one\ntwo\nthree\nFOUR\n");
  });

  it("keeps CRLF endings and the trailing newline", () => {
    const blocks = revertBlocks(file());
    const current = CURRENT.replace(/\n/g, "\r\n");
    expect(revertedBlock(blocks[0]!, current)).toBe("one\r\ntwo\r\nthree\r\nFOUR\r\n");
  });

  it("leaves a file that changed since the diff alone", () => {
    const blocks = revertBlocks(file());
    expect(revertedBlock(blocks[1]!, "one\nTWO\nthree\nFIVE\n")).toBeUndefined();
  });

  it("maps either side of a rendered block to the block", () => {
    const blocks = revertBlocks(file());
    expect(blockAt(blocks, { lineNumber: 2, side: "deletions" })?.removed).toEqual(["two"]);
    expect(blockAt(blocks, { lineNumber: 2, side: "additions" })?.added).toEqual(["TWO"]);
    expect(blockAt(blocks, { lineNumber: 2 })?.removed).toEqual(["two"]);
    expect(blockAt(blocks, { lineNumber: 4, side: "deletions" })?.removed).toEqual(["four"]);
    expect(blockAt(blocks, { lineNumber: 3, side: "deletions" })).toBeUndefined();
  });

  it("matches every line of a multi-line block", () => {
    const multi = `--- a/a.txt
+++ b/a.txt
@@ -1,4 +1,4 @@
 uno
-dos
-tres
+DOS
+TRES
 cuatro
`;
    const blocks = revertBlocks(parsePatchFiles(multi)[0]!.files[0]!);
    expect(blockAt(blocks, { lineNumber: 3, side: "deletions" })?.removed).toEqual(["dos", "tres"]);
    expect(blockAt(blocks, { lineNumber: 3, side: "additions" })?.added).toEqual(["DOS", "TRES"]);
    expect(blockAt(blocks, { lineNumber: 3 })?.added).toEqual(["DOS", "TRES"]);
  });

  it("reverts the last of two blocks after the first line changed", () => {
    const two = `--- a/ocho.txt
+++ b/ocho.txt
@@ -1,8 +1,8 @@
-uno
+UNO
 dos
 tres
 cuatro
 cinco
 seis
 siete
-ocho,otra
+OCHO,OTRA
`;
    const blocks = revertBlocks(parsePatchFiles(two)[0]!.files[0]!);
    expect(blocks.map((block) => block.additionStart)).toEqual([1, 8]);
    expect(blockAt(blocks, { lineNumber: 8, side: "additions" })?.added).toEqual(["OCHO,OTRA"]);
    const current = "UNO\ndos\ntres\ncuatro\ncinco\nseis\nsiete\nOCHO,OTRA\n";
    expect(revertedBlock(blocks[1]!, current)).toBe("UNO\ndos\ntres\ncuatro\ncinco\nseis\nsiete\nocho,otra\n");
  });
});
