import type { FileDiffMetadata } from "@pierre/diffs";

const CRLF = "\r\n";
const LF = "\n";

export type RevertBlock = {
  key: string;
  additionStart: number;
  deletionStart: number;
  added: string[];
  removed: string[];
};

export type RevertLine = { lineNumber: number; side?: "deletions" | "additions" };

function lineText(line: string): string {
  return line.replace(/\r?\n$/, "");
}

export function revertBlocks(file: FileDiffMetadata): RevertBlock[] {
  return file.hunks.flatMap((hunk) =>
    hunk.hunkContent.flatMap((content) => {
      if (content.type !== "change") return [];
      const additionStart = hunk.additionStart + content.additionLineIndex - hunk.additionLineIndex;
      const deletionStart = hunk.deletionStart + content.deletionLineIndex - hunk.deletionLineIndex;
      return [
        {
          key: `${deletionStart}:${additionStart}`,
          additionStart,
          deletionStart,
          added: file.additionLines
            .slice(content.additionLineIndex, content.additionLineIndex + content.additions)
            .map(lineText),
          removed: file.deletionLines
            .slice(content.deletionLineIndex, content.deletionLineIndex + content.deletions)
            .map(lineText),
        },
      ];
    }),
  );
}

function within(start: number, count: number, lineNumber: number): boolean {
  return count > 0 && lineNumber >= start && lineNumber < start + count;
}

export function blockAt(blocks: readonly RevertBlock[], line: RevertLine): RevertBlock | undefined {
  return blocks.find((block) => {
    const deletions = within(block.deletionStart, block.removed.length, line.lineNumber);
    const additions = within(block.additionStart, block.added.length, line.lineNumber);
    if (line.side === "deletions") return deletions;
    if (line.side === "additions") return additions;
    return deletions || additions;
  });
}

function currentLines(current: string): string[] {
  if (current === "") return [];
  const body = current.endsWith(CRLF) ? current.slice(0, -CRLF.length) : current.replace(/\n$/, "");
  return body.split(current.includes(CRLF) ? CRLF : LF);
}

export function revertedBlock(block: RevertBlock, current: string): string | undefined {
  const eol = current.includes(CRLF) ? CRLF : LF;
  const lines = currentLines(current);
  const at = block.additionStart - 1;
  if (at < 0 || at + block.added.length > lines.length) return undefined;
  for (let index = 0; index < block.added.length; index += 1) {
    if (lines[at + index] !== block.added[index]) return undefined;
  }
  const next = [...lines.slice(0, at), ...block.removed, ...lines.slice(at + block.added.length)];
  if (next.length === 0) return "";
  const trailing = current === "" || current.endsWith(LF);
  return `${next.join(eol)}${trailing ? eol : ""}`;
}
