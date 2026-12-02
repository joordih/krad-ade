import {
  clampShare,
  isTabKey,
  ordered,
  snapShare,
  splitIdFor,
  type Arrangement,
  type Pane,
  type PaneAxis,
  type PaneNode,
  type TabKey,
  MAX_PANES,
} from "./panes";

export type PaneStorage = Pick<Storage, "getItem" | "setItem" | "removeItem">;

const STORAGE_PREFIX = "krad-web-panes:";
const KEY_SEPARATOR = "|";
const FIRST = 0;

export function panesKey(runtime: string, environment: string, session: number): string {
  return `${STORAGE_PREFIX}${runtime}${KEY_SEPARATOR}${environment}${KEY_SEPARATOR}${session}`;
}

export function arrangementStorage(): PaneStorage | undefined {
  try {
    return typeof localStorage === "undefined" ? undefined : localStorage;
  } catch {
    return undefined;
  }
}

export function readArrangement(storage: PaneStorage | undefined, key: string): Arrangement | undefined {
  if (!storage) return undefined;
  try {
    return parseArrangement(storage.getItem(key));
  } catch {
    return undefined;
  }
}

export function writeArrangement(storage: PaneStorage | undefined, key: string, arrangement: Arrangement): void {
  if (!storage) return;
  try {
    storage.setItem(key, JSON.stringify(arrangement));
  } catch {
    return;
  }
}

function record(value: unknown): Record<string, unknown> | undefined {
  return typeof value === "object" && value !== null ? (value as Record<string, unknown>) : undefined;
}

function isAxis(value: unknown): value is PaneAxis {
  return value === "horizontal" || value === "vertical";
}

function readNode(
  value: unknown,
  ids: Set<string>,
  seen: Set<string>,
  splits: Set<string>,
): PaneNode | undefined {
  const node = record(value);
  if (!node) return undefined;
  if (node.kind === "pane") {
    const id = node.id;
    if (typeof id !== "string" || !ids.has(id) || seen.has(id)) return undefined;
    seen.add(id);
    return { kind: "pane", id };
  }
  if (node.kind !== "split") return undefined;
  const id = node.id;
  const ratio = node.ratio;
  if (typeof id !== "string" || id.length === 0 || splits.has(id) || !isAxis(node.axis)) return undefined;
  if (typeof ratio !== "number" || !Number.isFinite(ratio)) return undefined;
  splits.add(id);
  const first = readNode(node.first, ids, seen, splits);
  const second = readNode(node.second, ids, seen, splits);
  if (!first || !second) return undefined;
  return { kind: "split", id, axis: node.axis, ratio: clampShare(snapShare(ratio)), first, second };
}

function readPane(value: unknown, ids: Set<string>, tabs: Set<TabKey>): Pane | undefined {
  const pane = record(value);
  if (!pane) return undefined;
  const id = pane.id;
  if (typeof id !== "string" || id.length === 0 || ids.has(id)) return undefined;
  ids.add(id);
  const known = pane.tabs;
  if (!Array.isArray(known)) return undefined;
  const keys: TabKey[] = [];
  for (const key of known) {
    if (!isTabKey(key) || tabs.has(key)) return undefined;
    tabs.add(key);
    keys.push(key);
  }
  const active = typeof pane.active === "string" ? pane.active : undefined;
  if (active !== undefined && !keys.includes(active)) return undefined;
  return { id, tabs: keys, active: active ?? keys[FIRST] };
}

function arrangementOf(value: unknown): Arrangement | undefined {
  const data = record(value);
  if (!data) return undefined;
  const values = data.panes;
  if (!Array.isArray(values) || values.length === 0 || values.length > MAX_PANES) return undefined;
  const ids = new Set<string>();
  const tabs = new Set<TabKey>();
  const panes: Pane[] = [];
  for (const value of values) {
    const pane = readPane(value, ids, tabs);
    if (!pane) return undefined;
    panes.push(pane);
  }
  const seen = new Set<string>();
  const splits = new Set<string>();
  const root = readNode(data.root, ids, seen, splits);
  if (!root || seen.size !== ids.size) return undefined;
  const focused = data.focused;
  if (typeof focused !== "string" || !ids.has(focused)) return undefined;
  const next = data.next;
  if (typeof next !== "number" || !Number.isInteger(next) || next < 1) return undefined;
  if (ids.has(`pane-${next}`) || splits.has(splitIdFor(next))) return undefined;
  return ordered({ panes, root, focused, next });
}

export function parseArrangement(text: string | null): Arrangement | undefined {
  if (!text) return undefined;
  try {
    return arrangementOf(JSON.parse(text));
  } catch {
    return undefined;
  }
}
