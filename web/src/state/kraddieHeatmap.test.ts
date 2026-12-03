import { describe, expect, it } from "vitest";
import type { KraddieActivity } from "../protocol/KraddieActivity";
import { buildHeatmap, dateKey, heatDayValue, heatLevel, type HeatMetric } from "./kraddieHeatmap";

function day(runs: number, lines = 0, tokens = 0, cost = 0) {
  return {
    runs,
    routines: 0,
    sessions: 0,
    prs_merged: 0,
    lines_added: lines,
    lines_removed: lines,
    spend: {
      tokens: { input: tokens, output: 0, cache_read: 0, cache_write: 0 },
      cost,
    },
  };
}

const activity: KraddieActivity = {
  days: {
    "2026-06-07": day(1),
    "2026-06-08": day(2, 5, 100, 10),
    "2026-06-09": day(0, 0, 0, 0),
    "2026-06-10": day(4, 10, 300, 40),
  },
};

describe("kraddie heatmap", () => {
  it("builds six months of Sunday-first weeks through today", () => {
    const map = buildHeatmap(activity, new Date(2026, 5, 10));
    expect(map.first).toBe("2025-12-11");
    expect(map.last).toBe("2026-06-10");
    expect(map.weeks).toHaveLength(27);
    expect(map.weeks[0]).toHaveLength(7);
    expect(map.weeks[0]?.[0]).toBeNull();
    const cell = map.weeks.flat().find((known) => known?.date === "2026-06-10");
    expect(cell?.value).toBe(4);
    expect(cell?.level).toBe(4);
    expect(map.total).toBe(7);
    expect(map.months.map((month) => month.label)).toEqual(["Dec", "Jan", "Feb", "Mar", "Apr", "May", "Jun"]);
  });

  it("scores activity against the busiest day", () => {
    expect(heatLevel(0, 4)).toBe(0);
    expect(heatLevel(1, 4)).toBe(1);
    expect(heatLevel(2, 4)).toBe(2);
    expect(heatLevel(3, 4)).toBe(3);
    expect(heatLevel(4, 4)).toBe(4);
    expect(heatLevel(5, 0)).toBe(0);
  });

  it("reads runs, changed lines, tokens and cost", () => {
    const dayValue = activity.days["2026-06-10"];
    expect(dayValue && heatDayValue(dayValue, "runs")).toBe(4);
    expect(dayValue && heatDayValue(dayValue, "lines_changed")).toBe(20);
    expect(dayValue && heatDayValue(dayValue, "tokens")).toBe(300);
    expect(dayValue && heatDayValue(dayValue, "cost")).toBe(40);
    const metrics: HeatMetric[] = ["runs", "lines_changed", "tokens", "cost"];
    expect(metrics.map((metric) => buildHeatmap(activity, new Date(2026, 5, 10), metric).total)).toEqual([7, 30, 400, 50]);
  });

  it("keys dates in local time", () => {
    expect(dateKey(new Date(2026, 0, 2))).toBe("2026-01-02");
  });
});
