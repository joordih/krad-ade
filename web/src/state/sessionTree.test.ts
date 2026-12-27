import { describe, expect, it } from "vitest";
import type { Session } from "../protocol/Session";
import type { SessionItem } from "./sessions";
import { sessionTree, twigOf } from "./sessionTree";

function item(id: number, workers: number[] = [], runtime = "local"): SessionItem {
  const lead = { preset: "ClaudeCode", model: null, workers: workers.map((session) => ({ terminal: session, task: "", session })) };
  return {
    runtime,
    environment: "work",
    session: { id, name: `s${id}`, lead: workers.length > 0 ? lead : null } as unknown as Session,
    nodes: [],
    state: "Idle",
    cloud: false,
  };
}

const ids = (items: readonly SessionItem[]) => sessionTree(items).map((row) => [row.item.session.id, row.twig.worker]);

describe("the session tree", () => {
  it("draws the same branches as the desktop", () => {
    const workers = [false, true, true, false];
    expect(workers.map((_, index) => twigOf(workers, index))).toEqual([
      { worker: false, nextSession: true, nextWorker: true },
      { worker: true, nextSession: true, nextWorker: true },
      { worker: true, nextSession: true, nextWorker: false },
      { worker: false, nextSession: false, nextWorker: false },
    ]);
  });

  it("puts workers under their lead wherever they were listed", () => {
    expect(ids([item(3), item(1, [3, 4]), item(2), item(4)])).toEqual([
      [1, false],
      [3, true],
      [4, true],
      [2, false],
    ]);
  });

  it("keeps a session whose lead is on another runtime at the top level", () => {
    expect(ids([item(1, [2]), item(2, [], "runner:1")])).toEqual([
      [1, false],
      [2, false],
    ]);
  });

  it("lists every session once when leads point at each other", () => {
    expect(ids([item(1, [2]), item(2, [1])])).toEqual([
      [1, false],
      [2, true],
    ]);
  });
});
