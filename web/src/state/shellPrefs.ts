export const SIDEBAR_COLLAPSED_KEY = "krad-web:sidebar-collapsed";

export const SIDEBAR_WIDTH_KEY = "krad-web:sidebar-width";
export const FOLDED_GROUPS_KEY = "krad-web:folded-groups";

export const DEFAULT_SIDEBAR_WIDTH = 240;
export const MIN_SIDEBAR_WIDTH = 192;
export const MAX_SIDEBAR_WIDTH = 440;
const ROOM_BESIDE_SIDEBAR = 452;

export function clampSidebarWidth(width: number, available: number): number {
  if (!Number.isFinite(width)) return DEFAULT_SIDEBAR_WIDTH;
  const most = Math.min(MAX_SIDEBAR_WIDTH, Math.max(MIN_SIDEBAR_WIDTH, available - ROOM_BESIDE_SIDEBAR));
  return Math.round(Math.min(most, Math.max(MIN_SIDEBAR_WIDTH, width)));
}

export function readSidebarWidth(available: number, storage: Pick<Storage, "getItem"> = localStorage): number {
  try {
    const stored = storage.getItem(SIDEBAR_WIDTH_KEY);
    return clampSidebarWidth(stored ? Number(stored) : DEFAULT_SIDEBAR_WIDTH, available);
  } catch {
    return DEFAULT_SIDEBAR_WIDTH;
  }
}

export function writeSidebarWidth(width: number, storage: Pick<Storage, "setItem"> = localStorage): void {
  try {
    storage.setItem(SIDEBAR_WIDTH_KEY, String(width));
  } catch {
    return;
  }
}

export function groupFoldKey(environment: string, group: number | string | undefined): string {
  return JSON.stringify([environment, group ?? null]);
}

export function toggleFold(folded: ReadonlySet<string>, key: string): ReadonlySet<string> {
  const next = new Set(folded);
  if (!next.delete(key)) next.add(key);
  return next;
}

export function readFoldedGroups(storage: Pick<Storage, "getItem"> = localStorage): ReadonlySet<string> {
  try {
    const stored: unknown = JSON.parse(storage.getItem(FOLDED_GROUPS_KEY) ?? "[]");
    return new Set(Array.isArray(stored) ? stored.filter((key): key is string => typeof key === "string") : []);
  } catch {
    return new Set();
  }
}

export function writeFoldedGroups(folded: ReadonlySet<string>, storage: Pick<Storage, "setItem"> = localStorage): void {
  try {
    storage.setItem(FOLDED_GROUPS_KEY, JSON.stringify([...folded]));
  } catch {
    return;
  }
}

export function readSidebarCollapsed(storage: Pick<Storage, "getItem"> = localStorage): boolean {
  try {
    return storage.getItem(SIDEBAR_COLLAPSED_KEY) === "true";
  } catch {
    return false;
  }
}

export function writeSidebarCollapsed(collapsed: boolean, storage: Pick<Storage, "setItem"> = localStorage): void {
  try {
    storage.setItem(SIDEBAR_COLLAPSED_KEY, collapsed ? "true" : "false");
  } catch {
    return;
  }
}
