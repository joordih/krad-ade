import type { EditLine } from "../../../protocol/EditLine";
import type { FileEdit } from "../../../protocol/FileEdit";
import type { ShownOutput } from "../../../protocol/ShownOutput";
import type { ToolCall } from "../../../protocol/ToolCall";

export const SHOWN_LINES = 24;

export function editCounts(edits: readonly FileEdit[] | null | undefined): string | null {
  let added = 0;
  let removed = 0;
  for (const edit of edits ?? []) {
    for (const line of edit.lines) {
      if (line.change === "Added") added += 1;
      else if (line.change === "Removed") removed += 1;
    }
  }
  return added + removed === 0 ? null : `+${added} -${removed}`;
}

export function shownEditLines(lines: readonly EditLine[], limit: number = SHOWN_LINES): { lines: EditLine[]; hidden: number } {
  const shown = lines.slice(0, limit);
  return { lines: shown, hidden: Math.max(lines.length - shown.length, 0) };
}

export function lineNumber(line: EditLine): number | null {
  return line.new_line ?? line.old_line ?? null;
}

export function numberedLines(lines: readonly EditLine[]): boolean {
  return lines.some((line) => lineNumber(line) !== null);
}

export function signOf(line: EditLine): string {
  if (line.change === "Added") return "+";
  if (line.change === "Removed") return "-";
  return "";
}

export function hasToolDetails(call: ToolCall, output: ShownOutput | undefined): boolean {
  return (call.edits?.length ?? 0) > 0 || output !== undefined;
}

export function toolFailed(output: ShownOutput | undefined): string | null {
  return output?.failure ?? null;
}
