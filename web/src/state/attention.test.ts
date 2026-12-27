import { describe, expect, it } from "vitest";
import type { AttentionKind } from "../protocol/AttentionKind";
import type { AttentionNotice } from "../protocol/AttentionNotice";
import type { AttentionWaiting } from "../protocol/AttentionWaiting";
import {
  ATTENTION_HISTORY_LIMIT,
  attentionCleared,
  attentionFromSnapshot,
  attentionLeft,
  attentionRaised,
  EMPTY_ATTENTION,
  inboxHistory,
  inboxWaiting,
  INBOX_FILTERS,
  mostUrgent,
  nextSpot,
  relativeAge,
  spotsOf,
  urgentIn,
  type Attention,
} from "./attention";

const target = (terminal: number) => ({ environment: "main", terminal });
const at = (minute: number) => `2026-11-16T10:${String(minute).padStart(2, "0")}:00Z`;

function notice(terminal: number, kind: AttentionKind, minute: number): AttentionNotice {
  return { target: target(terminal), kind, title: `agent ${terminal}`, at: at(minute) };
}

function waiting(terminal: number, kind: AttentionKind, minute: number): AttentionWaiting {
  return { target: target(terminal), kind, since: at(minute) };
}

const environment = {
  name: "main",
  nodes: [
    { id: 1, title: "First agent" },
    { id: 2, title: "Second agent" },
  ],
};

const now = Date.parse(at(30));

describe("attention state", () => {
  it("replaces a raised target in the queue and keeps the newest history first", () => {
    let attention: Attention = EMPTY_ATTENTION;
    attention = attentionRaised(attention, notice(1, "ask", 1));
    attention = attentionRaised(attention, notice(1, "permission", 2));
    expect(attention.waiting).toHaveLength(1);
    expect(attention.waiting[0]?.kind).toBe("permission");
    expect(attention.history.map((entry) => entry.kind)).toEqual(["permission", "ask"]);
  });

  it("forgets a target that stopped waiting and clears only the log", () => {
    const started = attentionRaised(attentionRaised(EMPTY_ATTENTION, notice(1, "ask", 1)), notice(2, "error", 2));
    const left = attentionLeft(started, target(1));
    expect(left.waiting.map((entry) => entry.target.terminal)).toEqual([2]);
    expect(left.history).toHaveLength(2);
    expect(attentionCleared(left).history).toHaveLength(0);
    expect(attentionCleared(left).waiting).toHaveLength(1);
  });

  it("reads a snapshot's history newest first", () => {
    const attention = attentionFromSnapshot({
      waiting: [waiting(3, "finished", 3)],
      history: [notice(1, "ask", 1), notice(2, "error", 2)],
    });
    expect(attention.waiting[0]?.target.terminal).toBe(3);
    expect(attention.history.map((entry) => entry.target.terminal)).toEqual([2, 1]);
  });

  it("walks one runtime's queue oldest first and wraps", () => {
    const spots = spotsOf({ local: { attention: { ...EMPTY_ATTENTION, waiting: [waiting(2, "ask", 2), waiting(1, "permission", 1), waiting(3, "error", 3)] } } });
    expect(spots.map((spot) => spot.target.terminal)).toEqual([1, 2, 3]);
    expect(nextSpot(spots, target(2))?.target.terminal).toBe(3);
    expect(nextSpot(spots, target(3))?.target.terminal).toBe(1);
    expect(nextSpot(spots)?.target.terminal).toBe(1);
    expect(nextSpot(spots, target(9))?.target.terminal).toBe(1);
  });

  it("marks a session with the most urgent notice of its terminals", () => {
    const queue = [waiting(1, "finished", 1), waiting(2, "error", 2), waiting(3, "permission", 3)];
    expect(urgentIn(queue, "main", [1, 2])).toBe("error");
    expect(urgentIn(queue, "other", [1, 2])).toBeUndefined();
    expect(mostUrgent(["finished", "ask", "error"])).toBe("ask");
    expect(mostUrgent([])).toBeUndefined();
  });

  it("jumps across runtimes and wraps", () => {
    const views = {
      local: { attention: { ...EMPTY_ATTENTION, waiting: [waiting(2, "ask", 2)] } },
      "runner:1": { attention: { ...EMPTY_ATTENTION, waiting: [waiting(1, "error", 1)] } },
    };
    const spots = spotsOf(views);
    expect(spots.map((spot) => spot.runtime)).toEqual(["runner:1", "local"]);
    expect(nextSpot(spots)?.target.terminal).toBe(1);
    expect(nextSpot(spots, { environment: "main", terminal: 1 })?.target.terminal).toBe(2);
    expect(nextSpot(spots, { environment: "main", terminal: 2 })?.target.terminal).toBe(1);
    expect(nextSpot([])).toBeUndefined();
  });

  it("keeps at most a hundred history entries", () => {
    let attention = EMPTY_ATTENTION;
    for (let index = 0; index < ATTENTION_HISTORY_LIMIT + 5; index += 1) {
      attention = attentionRaised(attention, notice(index, "finished", index % 60));
    }
    expect(attention.history).toHaveLength(ATTENTION_HISTORY_LIMIT);
  });
});

describe("the attention inbox", () => {
  it("filters waiting rows by kind and orders them like the desktop queue", () => {
    const views = {
      local: {
        attention: {
          ...EMPTY_ATTENTION,
          waiting: [
            waiting(1, "finished", 1),
            waiting(2, "ask", 2),
            { ...waiting(1, "permission", 3), target: { environment: "main", terminal: 1 } },
          ],
        },
        environments: [environment],
      },
    };
    expect(inboxWaiting(views, "all").map((row) => [row.kind, row.title])).toEqual([
      ["permission", "First agent"],
      ["ask", "Second agent"],
      ["finished", "First agent"],
    ]);
    expect(inboxWaiting(views, "permission").map((row) => row.target.terminal)).toEqual([1]);
    expect(inboxWaiting(views, "error")).toEqual([]);
  });

  it("merges history from local and relayed runtimes newest first", () => {
    const views = {
      local: { attention: { ...EMPTY_ATTENTION, history: [notice(1, "ask", 4), notice(2, "finished", 2)] } },
      "runner:1": { attention: { ...EMPTY_ATTENTION, history: [notice(3, "error", 3)] } },
    };
    expect(inboxHistory(views, "all").map((row) => [row.runtime, row.target.terminal])).toEqual([
      ["local", 1],
      ["runner:1", 3],
      ["local", 2],
    ]);
    expect(inboxHistory(views, "error").map((row) => row.target.terminal)).toEqual([3]);
  });

  it("offers the desktop's five filters", () => {
    expect(INBOX_FILTERS.map((filter) => filter.label)).toEqual([
      "All",
      "Finished",
      "Asks",
      "Permissions",
      "Errors",
    ]);
  });

  it("writes ages the way the desktop tally does", () => {
    expect(relativeAge("2026-11-16T10:29:30Z", now)).toBe("now");
    expect(relativeAge(at(20), now)).toBe("10m");
    expect(relativeAge(at(0), now)).toBe("30m");
    expect(relativeAge("2026-11-16T08:30:00Z", now)).toBe("2h");
    expect(relativeAge("2026-11-14T10:30:00Z", now)).toBe("2d");
    expect(relativeAge("not a date", now).endsWith("d")).toBe(true);
  });
});
