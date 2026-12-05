import { describe, expect, it } from "vitest";
import type { Checklist } from "../../../protocol/Checklist";
import { checklistCurrent, checklistFinished, checklistRows, collapses, doneCount } from "./checklists";

const list = (statuses: Checklist["items"][number]["status"][]): Checklist => ({
  items: statuses.map((status, index) => ({ text: `step ${index}`, status })),
});

describe("checklists", () => {
  it("counts the finished steps", () => {
    expect(doneCount(list(["done", "pending", "done"]))).toBe(2);
    expect(checklistFinished(list(["done", "done"]))).toBe(true);
    expect(checklistFinished(list(["done", "pending"]))).toBe(false);
    expect(checklistFinished({ items: [] })).toBe(false);
  });

  it("picks the running step, then the next pending one, then the last", () => {
    expect(checklistCurrent(list(["done", "in_progress", "pending"]))?.text).toBe("step 1");
    expect(checklistCurrent(list(["done", "pending", "pending"]))?.text).toBe("step 1");
    expect(checklistCurrent(list(["done", "done"]))?.text).toBe("step 1");
    expect(checklistCurrent({ items: [] })).toBeUndefined();
  });

  it("collapses only long lists", () => {
    expect(collapses(list(["pending", "pending", "pending"]))).toBe(false);
    expect(collapses(list(["pending", "pending", "pending", "pending"]))).toBe(true);
    expect(checklistRows(list(["done", "pending", "pending", "pending"]), false).map((item) => item.text)).toEqual(["step 1"]);
    expect(checklistRows(list(["done", "pending", "pending", "pending"]), true)).toHaveLength(4);
  });
});
