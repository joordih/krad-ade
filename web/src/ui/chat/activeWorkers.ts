import type { WorkerItem } from "../../state/workers";

const WORKING = "Working…";
const WAITING = "Needs you";

export function workerWaits(item: Pick<WorkerItem, "needsYou" | "shownState">): boolean {
  return item.needsYou || item.shownState === "WaitingForInput";
}

export function activeWorkers(items: readonly WorkerItem[]): WorkerItem[] {
  return items.filter((item) => item.open && (workerWaits(item) || item.shownState === "Working"));
}

export function workerStatus(item: Pick<WorkerItem, "needsYou" | "shownState" | "activity">): string {
  if (workerWaits(item)) return WAITING;
  return item.activity || WORKING;
}
