export type PaneAxis = "horizontal" | "vertical";
export type TabKey = string;

export type PaneLeaf = { kind: "pane"; id: string };
export type PaneSplit = {
  kind: "split";
  id: string;
  axis: PaneAxis;
  ratio: number;
  first: PaneNode;
  second: PaneNode;
};
export type PaneNode = PaneLeaf | PaneSplit;

export type Pane = { id: string; tabs: TabKey[]; active: TabKey | undefined };
export type Arrangement = { panes: Pane[]; root: PaneNode; focused: string; next: number };

export * from "./paneStorage";

export const MAX_PANES = 4;
export const MIN_PANE_SHARE = 0.15;
export const DIVIDER_SNAPS: readonly number[] = [1 / 3, 0.5, 2 / 3, 0.25, 0.75];
export const DIVIDER_SNAP_DISTANCE = 0.03;

const NODE_PREFIX = "node:";
const FILE_PREFIX = "file:";
const DEFAULT_PANE = "pane-0";
const DEFAULT_SPLIT = "split-";
const FIRST = 0;
const HALF = 0.5;

export function nodeTabKey(id: number): TabKey {
  return `${NODE_PREFIX}${id}`;
}

export function fileTabKey(id: string): TabKey {
  return `${FILE_PREFIX}${id}`;
}

export function nodeIdOf(key: TabKey): number | undefined {
  if (!key.startsWith(NODE_PREFIX)) return undefined;
  const text = key.slice(NODE_PREFIX.length);
  if (!text) return undefined;
  const id = Number(text);
  return Number.isInteger(id) ? id : undefined;
}

export function fileIdOf(key: TabKey): string | undefined {
  if (!key.startsWith(FILE_PREFIX)) return undefined;
  const id = key.slice(FILE_PREFIX.length);
  return id.length > 0 ? id : undefined;
}

export function isTabKey(value: unknown): value is TabKey {
  return typeof value === "string" && (nodeIdOf(value) !== undefined || fileIdOf(value) !== undefined);
}

export function singlePane(tabs: readonly TabKey[] = []): Arrangement {
  return {
    panes: [{ id: DEFAULT_PANE, tabs: [...tabs], active: tabs[FIRST] }],
    root: { kind: "pane", id: DEFAULT_PANE },
    focused: DEFAULT_PANE,
    next: 1,
  };
}

export function paneById(arrangement: Arrangement, id: string): Pane | undefined {
  return arrangement.panes.find((pane) => pane.id === id);
}

export function focusedPane(arrangement: Arrangement): Pane | undefined {
  return paneById(arrangement, arrangement.focused);
}

export function paneOf(arrangement: Arrangement, key: TabKey): string | undefined {
  return arrangement.panes.find((pane) => pane.tabs.includes(key))?.id;
}

function leaves(node: PaneNode): PaneLeaf[] {
  if (node.kind === "pane") return [node];
  return [...leaves(node.first), ...leaves(node.second)];
}

export function paneOrder(arrangement: Arrangement): string[] {
  return leaves(arrangement.root).map((leaf) => leaf.id);
}

export function ordered(arrangement: Arrangement): Arrangement {
  const panes = paneOrder(arrangement)
    .map((id) => paneById(arrangement, id))
    .filter((pane): pane is Pane => pane !== undefined);
  if (panes.length !== arrangement.panes.length) return arrangement;
  return { ...arrangement, panes };
}

function replaceLeaf(node: PaneNode, target: string, make: (leaf: PaneLeaf) => PaneNode): PaneNode {
  if (node.kind === "pane") return node.id === target ? make(node) : node;
  const first = replaceLeaf(node.first, target, make);
  const second = replaceLeaf(node.second, target, make);
  if (first === node.first && second === node.second) return node;
  return { ...node, first, second };
}

function dropLeaf(node: PaneNode, target: string): PaneNode {
  if (node.kind === "pane") return node;
  if (node.first.kind === "pane" && node.first.id === target) return node.second;
  if (node.second.kind === "pane" && node.second.id === target) return node.first;
  return { ...node, first: dropLeaf(node.first, target), second: dropLeaf(node.second, target) };
}

function withRatio(node: PaneNode, split: string, ratio: number): PaneNode {
  if (node.kind === "pane") return node;
  if (node.id === split) return { ...node, ratio };
  return { ...node, first: withRatio(node.first, split, ratio), second: withRatio(node.second, split, ratio) };
}

function splitRatio(node: PaneNode, split: string): number | undefined {
  if (node.kind === "pane") return undefined;
  if (node.id === split) return node.ratio;
  return splitRatio(node.first, split) ?? splitRatio(node.second, split);
}

export function snapShare(ratio: number): number {
  const snap = DIVIDER_SNAPS.find((share) => Math.abs(ratio - share) < DIVIDER_SNAP_DISTANCE);
  return snap ?? ratio;
}

export function clampShare(ratio: number): number {
  return Math.min(1 - MIN_PANE_SHARE, Math.max(MIN_PANE_SHARE, ratio));
}

function sameArrangement(left: Arrangement, right: Arrangement): boolean {
  return JSON.stringify(left) === JSON.stringify(right);
}

export function reconcileArrangement(arrangement: Arrangement, tabs: readonly TabKey[]): Arrangement {
  const known = new Set(tabs);
  const seen = new Set<TabKey>();
  const emptied: string[] = [];
  const panes = arrangement.panes.map((pane) => {
    const kept = pane.tabs.filter((key) => known.has(key) && !seen.has(key));
    for (const key of kept) seen.add(key);
    if (pane.tabs.length > 0 && kept.length === 0) emptied.push(pane.id);
    const active = pane.active && kept.includes(pane.active) ? pane.active : kept[FIRST];
    return { ...pane, tabs: kept, active };
  });

  let root = arrangement.root;
  let focused = arrangement.focused;
  let remaining = panes;
  for (const id of emptied) {
    if (remaining.length <= 1) break;
    remaining = remaining.filter((pane) => pane.id !== id);
    root = dropLeaf(root, id);
    if (focused === id) focused = "";
  }

  let next = ordered({ ...arrangement, panes: remaining, root, focused });
  const first = next.panes[FIRST];
  if (!first) return arrangement;
  if (!next.panes.some((pane) => pane.id === next.focused)) next = { ...next, focused: first.id };

  const missing = tabs.filter((key) => !seen.has(key));
  if (missing.length > 0) {
    next = {
      ...next,
      panes: next.panes.map((pane) =>
        pane.id === next.focused
          ? { ...pane, tabs: [...pane.tabs, ...missing], active: pane.active ?? missing[FIRST] }
          : pane,
      ),
    };
  }

  return sameArrangement(arrangement, next) ? arrangement : next;
}

export function splitIdFor(next: number): string {
  return `${DEFAULT_SPLIT}${next}`;
}

export function splitPane(arrangement: Arrangement, axis: PaneAxis, key?: TabKey): Arrangement {
  const targetId = key === undefined ? arrangement.focused : paneOf(arrangement, key);
  if (targetId === undefined) return arrangement;
  const target = paneById(arrangement, targetId);
  if (!target || arrangement.panes.length >= MAX_PANES) return arrangement;
  if (key !== undefined && !target.tabs.includes(key)) return arrangement;

  const id = `pane-${arrangement.next}`;
  const split = splitIdFor(arrangement.next);
  const root = replaceLeaf(arrangement.root, targetId, (leaf) => ({
    kind: "split",
    id: split,
    axis,
    ratio: HALF,
    first: leaf,
    second: { kind: "pane", id },
  }));
  const moved = key === undefined ? target.tabs : target.tabs.filter((known) => known !== key);
  const panes = arrangement.panes.map((pane) =>
    pane.id === targetId
      ? { ...pane, tabs: moved, active: pane.active === key ? moved[FIRST] : pane.active }
      : pane,
  );
  panes.push({ id, tabs: key === undefined ? [] : [key], active: key });

  return ordered({ ...arrangement, panes, root, focused: id, next: arrangement.next + 1 });
}

export function closePane(arrangement: Arrangement, id: string): Arrangement {
  const closing = paneById(arrangement, id);
  if (!closing || arrangement.panes.length <= 1) return arrangement;
  const heirTabs = closing.tabs;
  const root = dropLeaf(arrangement.root, id);
  const remaining = arrangement.panes.filter((pane) => pane.id !== id);
  const heir = remaining[FIRST];
  if (!heir) return arrangement;
  const panes = remaining.map((pane) =>
    pane.id === heir.id ? { ...pane, tabs: [...pane.tabs, ...heirTabs], active: pane.active ?? heirTabs[FIRST] } : pane,
  );
  return ordered({ ...arrangement, panes, root, focused: arrangement.focused === id ? heir.id : arrangement.focused });
}

function insertAt(tabs: readonly TabKey[], key: TabKey, index: number): TabKey[] {
  const clamped = Math.min(Math.max(index, 0), tabs.length);
  return [...tabs.slice(0, clamped), key, ...tabs.slice(clamped)];
}

export function moveTabToPane(
  arrangement: Arrangement,
  key: TabKey,
  target: string,
  index: number = Number.MAX_SAFE_INTEGER,
): Arrangement {
  const source = paneOf(arrangement, key);
  if (source === undefined || paneById(arrangement, target) === undefined) return arrangement;
  if (source === target) {
    const pane = paneById(arrangement, target);
    const from = pane ? pane.tabs.indexOf(key) : -1;
    if (from < 0) return arrangement;
    return reorderTab(arrangement, target, from, index);
  }

  let panes = arrangement.panes.map((pane) => {
    if (pane.id !== source) return pane;
    const tabs = pane.tabs.filter((known) => known !== key);
    return { ...pane, tabs, active: pane.active === key ? tabs[FIRST] : pane.active };
  });
  let root = arrangement.root;
  const leaving = paneById(arrangement, source);
  if (leaving && leaving.tabs.length <= 1 && panes.length > 1) {
    panes = panes.filter((pane) => pane.id !== source);
    root = dropLeaf(root, source);
  }
  panes = panes.map((pane) =>
    pane.id === target ? { ...pane, tabs: insertAt(pane.tabs, key, index), active: key } : pane,
  );
  return ordered({ ...arrangement, panes, root, focused: target });
}

export function reorderTab(arrangement: Arrangement, paneId: string, from: number, to: number): Arrangement {
  const pane = paneById(arrangement, paneId);
  if (!pane || from < 0 || from >= pane.tabs.length) return arrangement;
  const target = Math.min(Math.max(to, 0), pane.tabs.length - 1);
  if (from === target) return arrangement;
  const tabs = [...pane.tabs];
  const moved = tabs.splice(from, 1)[FIRST];
  if (moved === undefined) return arrangement;
  tabs.splice(target, 0, moved);
  return { ...arrangement, panes: arrangement.panes.map((known) => (known.id === paneId ? { ...known, tabs } : known)) };
}

export function nudgeTab(arrangement: Arrangement, key: TabKey, delta: number): Arrangement {
  const paneId = paneOf(arrangement, key);
  if (paneId === undefined) return arrangement;
  const pane = paneById(arrangement, paneId);
  if (!pane) return arrangement;
  return reorderTab(arrangement, paneId, pane.tabs.indexOf(key), pane.tabs.indexOf(key) + delta);
}

export function moveToOtherPane(arrangement: Arrangement, key: TabKey): Arrangement {
  const source = paneOf(arrangement, key);
  const target = arrangement.panes.find((pane) => pane.id !== source);
  return target ? moveTabToPane(arrangement, key, target.id) : arrangement;
}

export function showTab(arrangement: Arrangement, key: TabKey): Arrangement {
  const pane = arrangement.panes.find((known) => known.tabs.includes(key));
  if (!pane) return arrangement;
  if (pane.active === key && arrangement.focused === pane.id) return arrangement;
  return {
    ...arrangement,
    focused: pane.id,
    panes: arrangement.panes.map((known) => (known.id === pane.id ? { ...known, active: key } : known)),
  };
}

export function focusPane(arrangement: Arrangement, id: string): Arrangement {
  return paneById(arrangement, id) && arrangement.focused !== id ? { ...arrangement, focused: id } : arrangement;
}

export function resizeSplit(arrangement: Arrangement, split: string, ratio: number): Arrangement {
  if (!Number.isFinite(ratio)) return arrangement;
  const current = splitRatio(arrangement.root, split);
  if (current === undefined) return arrangement;
  const value = snapShare(clampShare(ratio));
  if (current === value) return arrangement;
  return { ...arrangement, root: withRatio(arrangement.root, split, value) };
}
