import type { Checklist } from "../../../protocol/Checklist";
import type { ChecklistItem } from "../../../protocol/ChecklistItem";

const COLLAPSE_ABOVE = 3;

export function doneCount(checklist: Checklist): number {
  return checklist.items.filter((item) => item.status === "done").length;
}

export function checklistFinished(checklist: Checklist): boolean {
  return checklist.items.length > 0 && checklist.items.every((item) => item.status === "done");
}

export function checklistCurrent(checklist: Checklist): ChecklistItem | undefined {
  return (
    checklist.items.find((item) => item.status === "in_progress") ??
    checklist.items.find((item) => item.status === "pending") ??
    checklist.items.at(-1)
  );
}

export function collapses(checklist: Checklist): boolean {
  return checklist.items.length > COLLAPSE_ABOVE;
}

export function checklistRows(checklist: Checklist, expanded: boolean): ChecklistItem[] {
  if (expanded || !collapses(checklist)) return checklist.items;
  const current = checklistCurrent(checklist);
  return current ? [current] : [];
}
