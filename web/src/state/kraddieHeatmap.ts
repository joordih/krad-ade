import type { KraddieActivity } from "../protocol/KraddieActivity";
import type { KraddieDay } from "../protocol/KraddieDay";

export type HeatMetric = "runs" | "lines_changed" | "tokens" | "cost";
export type HeatLevel = 0 | 1 | 2 | 3 | 4;

export type HeatCell = {
  date: string;
  day: KraddieDay;
  value: number;
  level: HeatLevel;
};

export type HeatMonth = {
  label: string;
  week: number;
};

export type HeatMap = {
  metric: HeatMetric;
  first: string;
  last: string;
  weeks: Array<Array<HeatCell | null>>;
  months: HeatMonth[];
  total: number;
  max: number;
};

export const HEAT_MONTHS = 6;
export const HEAT_DAYS = 7;
export const HEAT_LABEL_GAP = 3;

export const HEAT_METRICS: ReadonlyArray<{ id: HeatMetric; label: string; short: string }> = [
  { id: "runs", label: "Runs", short: "Runs" },
  { id: "lines_changed", label: "Lines changed", short: "Lines" },
  { id: "tokens", label: "Tokens", short: "Tokens" },
  { id: "cost", label: "Cost", short: "Cost" },
];

const ZERO_DAY: KraddieDay = {
  runs: 0,
  routines: 0,
  sessions: 0,
  prs_merged: 0,
  lines_added: 0,
  lines_removed: 0,
  spend: { tokens: { input: 0, output: 0, cache_read: 0, cache_write: 0 }, cost: 0 },
};

export function heatMetricLabel(metric: HeatMetric): string {
  return HEAT_METRICS.find((known) => known.id === metric)?.label ?? "Runs";
}

export function heatDayValue(day: KraddieDay, metric: HeatMetric): number {
  if (metric === "lines_changed") return day.lines_added + day.lines_removed;
  if (metric === "tokens") {
    const tokens = day.spend.tokens;
    return tokens.input + tokens.output + tokens.cache_read + tokens.cache_write;
  }
  if (metric === "cost") return day.spend.cost;
  return day.runs;
}

export function dateKey(date: Date): string {
  const year = date.getFullYear();
  const month = `${date.getMonth() + 1}`.padStart(2, "0");
  const day = `${date.getDate()}`.padStart(2, "0");
  return `${year}-${month}-${day}`;
}

export function buildHeatmap(activity: KraddieActivity, today: Date, metric: HeatMetric = "runs"): HeatMap {
  const last = new Date(today.getFullYear(), today.getMonth(), today.getDate());
  const first = shiftMonths(last, -HEAT_MONTHS);
  first.setDate(first.getDate() + 1);
  const cells = collectCells(activity, first, last, metric);
  const values = cells.map((cell) => cell.value);
  const max = values.length === 0 ? 0 : Math.max(...values);
  const total = values.reduce((sum, value) => sum + value, 0);
  const weeks = buildWeeks(cells, first, last, max);
  return {
    metric,
    first: dateKey(first),
    last: dateKey(last),
    weeks,
    months: monthLabels(weeks),
    total,
    max,
  };
}

export function heatLevel(value: number, max: number): HeatLevel {
  if (value <= 0 || max <= 0) return 0;
  const level = Math.ceil((value * 4) / max);
  return Math.min(4, Math.max(1, level)) as HeatLevel;
}

function collectCells(
  activity: KraddieActivity,
  first: Date,
  last: Date,
  metric: HeatMetric,
): HeatCell[] {
  const cells: HeatCell[] = [];
  const cursor = new Date(first.getFullYear(), first.getMonth(), first.getDate());
  while (cursor <= last) {
    const key = dateKey(cursor);
    const day = activity.days[key] ?? ZERO_DAY;
    cells.push({ date: key, day, value: heatDayValue(day, metric), level: 0 });
    cursor.setDate(cursor.getDate() + 1);
  }
  return cells;
}

function buildWeeks(cells: HeatCell[], first: Date, last: Date, max: number): Array<Array<HeatCell | null>> {
  const index = new Map(cells.map((cell) => [cell.date, cell]));
  const weeks: Array<Array<HeatCell | null>> = [];
  const cursor = new Date(first.getFullYear(), first.getMonth(), first.getDate() - first.getDay());
  while (cursor <= last) {
    const week: Array<HeatCell | null> = [];
    for (let day = 0; day < HEAT_DAYS; day += 1) {
      const cell = index.get(dateKey(cursor));
      week.push(cell ? { ...cell, level: heatLevel(cell.value, max) } : null);
      cursor.setDate(cursor.getDate() + 1);
    }
    weeks.push(week);
  }
  return weeks;
}

function monthLabels(weeks: Array<Array<HeatCell | null>>): HeatMonth[] {
  const candidates: HeatMonth[] = [];
  let previous = "";
  weeks.forEach((week, index) => {
    const cell = week.find((known) => known !== null);
    if (!cell) return;
    const label = shortMonth(cell.date);
    if (label !== previous) {
      candidates.push({ label, week: index });
      previous = label;
    }
  });
  const labels: HeatMonth[] = [];
  for (const candidate of candidates) {
    const last = labels[labels.length - 1];
    if (last && candidate.week - last.week < HEAT_LABEL_GAP) labels[labels.length - 1] = candidate;
    else labels.push(candidate);
  }
  return labels;
}

function shortMonth(date: string): string {
  const [, month] = date.split("-").map(Number);
  const known = new Date(2000, (month ?? 1) - 1, 1);
  return known.toLocaleString("en", { month: "short" });
}

function shiftMonths(date: Date, months: number): Date {
  const wanted = new Date(date.getFullYear(), date.getMonth() + months, 1);
  const lastDay = new Date(wanted.getFullYear(), wanted.getMonth() + 1, 0).getDate();
  wanted.setDate(Math.min(date.getDate(), lastDay));
  return wanted;
}
