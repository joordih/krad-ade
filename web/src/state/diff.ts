import { parsePatchFiles, type FileDiffMetadata } from "@pierre/diffs";
import type { FileChange } from "../protocol/FileChange";
import type { LineCount } from "../protocol/LineCount";

export type ParsedDiff = { file: FileDiffMetadata; lines: LineCount };

const FIRST_PATCH = 0;
const FIRST_FILE = 0;

export function parseDiffText(text: string, cacheKey?: string): ParsedDiff | undefined {
  if (text.trim() === "") return undefined;
  let parsed;
  try {
    parsed = parsePatchFiles(text, cacheKey ? { cacheKeyPrefix: cacheKey } : undefined);
  } catch {
    return undefined;
  }
  const file = parsed[FIRST_PATCH]?.files[FIRST_FILE];
  if (!file) return undefined;
  return { file, lines: diffLines(file) };
}

const DIFF_HEADER = "diff --git ";
const OLD_HEADER = "--- ";
const NEW_HEADER = "+++ ";
const OLD_PREFIX = "a/";
const NEW_PREFIX = "b/";
const DEV_NULL = "/dev/null";

function diffHeaders(change: FileChange): string {
  const oldPath = `${OLD_PREFIX}${change.origin ?? change.path}`;
  const newPath = `${NEW_PREFIX}${change.path}`;
  if (change.kind === "untracked" || change.kind === "added") {
    return `${OLD_HEADER}${DEV_NULL}\n${NEW_HEADER}${newPath}\n`;
  }
  if (change.kind === "deleted") {
    return `${OLD_HEADER}${oldPath}\n${NEW_HEADER}${DEV_NULL}\n`;
  }
  return `${OLD_HEADER}${oldPath}\n${NEW_HEADER}${newPath}\n`;
}

export function diffWithHeaders(text: string, change: FileChange): string {
  if (text.startsWith(DIFF_HEADER) || text.startsWith(OLD_HEADER)) return text;
  return `${diffHeaders(change)}${text}`;
}

export function diffLines(file: FileDiffMetadata): LineCount {
  return file.hunks.reduce<LineCount>(
    (total, hunk) => ({
      added: total.added + hunk.additionLines,
      removed: total.removed + hunk.deletionLines,
    }),
    { added: 0, removed: 0 },
  );
}

export function diffCaption(path: string, commit: string | undefined, shortSha: number): string {
  return commit ? `${commit.slice(0, shortSha)} · ${path}` : path;
}
