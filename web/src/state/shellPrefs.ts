export const SIDEBAR_COLLAPSED_KEY = "krad-web:sidebar-collapsed";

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
