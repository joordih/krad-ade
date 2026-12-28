import { describe, expect, it } from "vitest";
import type { WorkerItem } from "../../state/workers";
import { activeWorkers, workerStatus } from "./activeWorkers";

function item(change: Partial<WorkerItem>): WorkerItem {
  return {
    worker: {} as WorkerItem["worker"],
    terminal: 1,
    task: "bus",
    open: true,
    node: undefined,
    state: "Working",
    shownState: "Working",
    needsYou: false,
    activity: "",
    ask: undefined,
    spent: null,
    group: null,
    session: undefined,
    reopenable: false,
    ...change,
  };
}

describe("workers above the composer", () => {
  it("lists only the workers that run or wait for the user", () => {
    const items = [
      item({ terminal: 1 }),
      item({ terminal: 2, shownState: "Done" }),
      item({ terminal: 3, shownState: "WaitingForInput" }),
      item({ terminal: 4, open: false }),
      item({ terminal: 5, shownState: "Idle" }),
    ];
    expect(activeWorkers(items).map((known) => known.terminal)).toEqual([1, 3]);
  });

  it("tells what a worker does, or that it needs the user", () => {
    expect(workerStatus(item({ activity: "Editing bus.rs" }))).toBe("Editing bus.rs");
    expect(workerStatus(item({}))).toBe("Working…");
    expect(workerStatus(item({ shownState: "WaitingForInput" }))).toBe("Needs you");
    expect(workerStatus(item({ needsYou: true, activity: "Editing bus.rs" }))).toBe("Needs you");
  });
});
