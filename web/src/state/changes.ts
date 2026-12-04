import type { ChangesRead } from "../protocol/ChangesRead";
import type { FilePatch } from "../protocol/FilePatch";
import type { Hunk } from "../protocol/Hunk";
import type { HunkFingerprint } from "../protocol/HunkFingerprint";
import type { LineCount } from "../protocol/LineCount";
import type { PatchBody } from "../protocol/PatchBody";

export function sessionChangesKey(environment: string, session: number): string {
  return `${environment}/${session}`;
}

export function textHunks(patch: FilePatch): Hunk[] {
  return patch.body.body === "text" ? patch.body.of : [];
}

export function fileFingerprints(patch: FilePatch): HunkFingerprint[] {
  return textHunks(patch).map((hunk) => hunk.fingerprint);
}

export function hunkCount(hunk: Hunk, kind: "added" | "removed"): number {
  return hunk.lines.filter((line) => line.kind === kind).length;
}

export function patchLines(patch: FilePatch): LineCount {
  return textHunks(patch).reduce<LineCount>(
    (total, hunk) => ({
      added: total.added + hunkCount(hunk, "added"),
      removed: total.removed + hunkCount(hunk, "removed"),
    }),
    { added: 0, removed: 0 },
  );
}

export function isReviewed(hunk: Hunk, reviewed: readonly HunkFingerprint[]): boolean {
  return reviewed.includes(hunk.fingerprint);
}

export function fileReviewed(patch: FilePatch, reviewed: readonly HunkFingerprint[]): boolean {
  const hunks = textHunks(patch);
  return hunks.length > 0 && hunks.every((hunk) => isReviewed(hunk, reviewed));
}

export function reviewedFiles(files: readonly FilePatch[], reviewed: readonly HunkFingerprint[]): number {
  return files.filter((patch) => fileReviewed(patch, reviewed)).length;
}

export function changesSummary(files: readonly FilePatch[], reviewed: readonly HunkFingerprint[]): string {
  const filesLabel = files.length === 1 ? "file" : "files";
  return `${files.length} ${filesLabel} · ${reviewedFiles(files, reviewed)} reviewed`;
}

export function changesNote(patch: FilePatch): string | undefined {
  const body: PatchBody = patch.body;
  switch (body.body) {
    case "binary":
      return "This file is not text, so only the whole file can be reverted.";
    case "submodule":
      return "This is a submodule; review it in its own repository.";
    case "renamed":
      return "This file was renamed; review and revert it with git.";
    default:
      return undefined;
  }
}

export function canReview(patch: FilePatch): boolean {
  return patch.body.body === "text" && textHunks(patch).length > 0;
}

export function canRevertFile(patch: FilePatch): boolean {
  return patch.body.body !== "submodule" && patch.body.body !== "renamed";
}

export function canRevertHunk(patch: FilePatch, hunk: Hunk): boolean {
  return canReview(patch) && textHunks(patch).includes(hunk);
}

export type HunkRow = {
  kind: "context" | "added" | "removed";
  text: string;
  newline: boolean;
  old: number | undefined;
  new: number | undefined;
};

export function hunkRows(hunk: Hunk): HunkRow[] {
  let old = hunk.old_start;
  let next = hunk.new_start;
  return hunk.lines.map((line) => {
    const row: HunkRow = {
      kind: line.kind,
      text: line.text,
      newline: line.newline,
      old: line.kind === "added" ? undefined : old,
      new: line.kind === "removed" ? undefined : next,
    };
    if (line.kind !== "added") old += 1;
    if (line.kind !== "removed") next += 1;
    return row;
  });
}

export type SplitRow = { left: HunkRow | undefined; right: HunkRow | undefined };

export function splitHunkRows(hunk: Hunk): SplitRow[] {
  const rows: SplitRow[] = [];
  let removed: HunkRow[] = [];
  let added: HunkRow[] = [];
  const flush = () => {
    const count = Math.max(removed.length, added.length);
    for (let at = 0; at < count; at += 1) rows.push({ left: removed[at], right: added[at] });
    removed = [];
    added = [];
  };
  for (const row of hunkRows(hunk)) {
    if (row.kind === "removed") removed.push(row);
    else if (row.kind === "added") added.push(row);
    else {
      flush();
      rows.push({ left: row, right: row });
    }
  }
  flush();
  return rows;
}

export function hunkLabel(hunk: Hunk): string {
  return `Lines ${hunk.new_start}`;
}

export function changesOf(read: ChangesRead | undefined): FilePatch[] {
  return read?.read === "ready" ? read.files : [];
}

export function repoOf(read: ChangesRead | undefined): string | undefined {
  return read?.read === "ready" ? read.repo : undefined;
}

export type PatchStatusTone = "added" | "removed" | "modified";

export function patchStatusTone(patch: FilePatch): PatchStatusTone {
  switch (patch.status) {
    case "added":
      return "added";
    case "deleted":
      return "removed";
    default:
      return "modified";
  }
}

export function patchMark(patch: FilePatch): string {
  switch (patch.status) {
    case "added":
      return "A";
    case "deleted":
      return "D";
    default:
      return "M";
  }
}
