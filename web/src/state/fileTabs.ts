import type { FileOpening } from "../protocol/FileOpening";
import type { FileView } from "../protocol/FileView";
import type { TerminalNode } from "../protocol/TerminalNode";

export type FileTab = { path: string; pinned: boolean; view: FileView };
export type FileTabs = { tabs: FileTab[]; shown: string | undefined };

export const NO_FILE_TABS: FileTabs = { tabs: [], shown: undefined };

const STORAGE_PREFIX = "krad-web-file-tabs:";
const KEY_SEPARATOR = "|";
const VIEW_SEPARATOR = ":";
const EDIT_VIEW = "edit";
const CHANGES_VIEW = "changes";
const COMMIT_VIEW = "commit";

export function viewKey(view: FileView): string {
  return typeof view === "string" ? view : `${COMMIT_VIEW}${VIEW_SEPARATOR}${view.commit}`;
}

export function fileTabId(tab: Pick<FileTab, "path" | "view">): string {
  return `${viewKey(tab.view)}${VIEW_SEPARATOR}${tab.path}`;
}

function sameTab(tab: FileTab, path: string, view: FileView): boolean {
  return tab.path === path && viewKey(tab.view) === viewKey(view);
}

export function openFileTab(state: FileTabs, path: string, view: FileView, opening: FileOpening): FileTabs {
  const pinned = opening === "pinned";
  const id = fileTabId({ path, view });
  if (state.tabs.some((tab) => sameTab(tab, path, view))) {
    const tabs = pinned ? state.tabs.map((tab) => (sameTab(tab, path, view) ? { ...tab, pinned } : tab)) : state.tabs;
    return { tabs, shown: id };
  }
  const preview = state.tabs.findIndex((tab) => !tab.pinned);
  if (preview >= 0 && !pinned) {
    return { tabs: state.tabs.map((tab, index) => (index === preview ? { path, pinned, view } : tab)), shown: id };
  }
  return { tabs: [...state.tabs, { path, pinned, view }], shown: id };
}

export function pinFileTab(state: FileTabs, id: string): FileTabs {
  return { ...state, tabs: state.tabs.map((tab) => (fileTabId(tab) === id ? { ...tab, pinned: true } : tab)) };
}

export function showFileTab(state: FileTabs, id: string): FileTabs {
  return state.tabs.some((tab) => fileTabId(tab) === id) ? { ...state, shown: id } : state;
}

export function hideFileTabs(state: FileTabs): FileTabs {
  return state.shown === undefined ? state : { ...state, shown: undefined };
}

export function closeFileTab(state: FileTabs, id: string): FileTabs {
  const index = state.tabs.findIndex((tab) => fileTabId(tab) === id);
  if (index < 0) return state;
  const tabs = state.tabs.filter((tab) => fileTabId(tab) !== id);
  if (state.shown !== id) return { tabs, shown: state.shown };
  const neighbour = tabs[Math.min(index, tabs.length - 1)];
  return { tabs, shown: neighbour ? fileTabId(neighbour) : undefined };
}

export function shownFileTab(state: FileTabs): FileTab | undefined {
  return state.tabs.find((tab) => fileTabId(tab) === state.shown);
}

export function runtimeFileNode(nodes: readonly TerminalNode[], path: string): TerminalNode | undefined {
  return nodes.find((node) => node.file?.path === path && (node.file.view ?? EDIT_VIEW) === EDIT_VIEW);
}

export function fileTabsKey(runtime: string, environment: string, session: number): string {
  return `${STORAGE_PREFIX}${runtime}${KEY_SEPARATOR}${environment}${KEY_SEPARATOR}${session}`;
}

function isFileView(value: unknown): value is FileView {
  if (value === EDIT_VIEW || value === CHANGES_VIEW) return true;
  if (typeof value !== "object" || value === null) return false;
  const commit = (value as Record<string, unknown>).commit;
  return typeof commit === "string";
}

function isFileTab(value: unknown): value is FileTab {
  if (typeof value !== "object" || value === null) return false;
  const tab = value as Record<string, unknown>;
  const view = tab.view ?? EDIT_VIEW;
  return typeof tab.path === "string" && typeof tab.pinned === "boolean" && isFileView(view);
}

export function parseFileTabs(text: string | null): FileTabs {
  if (!text) return NO_FILE_TABS;
  try {
    const value: unknown = JSON.parse(text);
    if (typeof value !== "object" || value === null) return NO_FILE_TABS;
    const { tabs, shown } = value as Record<string, unknown>;
    if (!Array.isArray(tabs)) return NO_FILE_TABS;
    const known = tabs.filter(isFileTab).map((tab) => ({ ...tab, view: tab.view ?? EDIT_VIEW }));
    const ids = new Set(known.map(fileTabId));
    const visible =
      typeof shown === "string" && ids.has(shown)
        ? shown
        : typeof shown === "string"
          ? known.filter((tab) => tab.path === shown).map(fileTabId)[0]
          : undefined;
    return { tabs: known, shown: visible };
  } catch {
    return NO_FILE_TABS;
  }
}

export function readFileTabs(storage: Pick<Storage, "getItem">, key: string): FileTabs {
  return parseFileTabs(storage.getItem(key));
}

export function writeFileTabs(storage: Pick<Storage, "setItem" | "removeItem">, key: string, state: FileTabs): void {
  if (state.tabs.length === 0) storage.removeItem(key);
  else storage.setItem(key, JSON.stringify(state));
}
