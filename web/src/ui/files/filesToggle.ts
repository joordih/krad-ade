import { isMacPlatform, shortcutFor, shortcutHint } from "../../state/keymap";
import { isSidePanelSection, type SidePanelSection } from "../../state/sidePanel";

export type ShortcutKey = Pick<KeyboardEvent, "code" | "metaKey" | "ctrlKey" | "altKey" | "shiftKey">;

const OPEN_KEY = "krad-web-files-open";
const OPEN_VALUE = "1";

export { isMacPlatform };

export function isFilesToggle(event: ShortcutKey, mac: boolean): boolean {
  return shortcutFor(event, mac) === "toggle-panel";
}

export function filesToggleHint(mac: boolean): string {
  return shortcutHint("toggle-panel", mac);
}

export function readFilesOpen(storage: Pick<Storage, "getItem">): boolean {
  return storage.getItem(OPEN_KEY) === OPEN_VALUE;
}

export function writeFilesOpen(storage: Pick<Storage, "setItem" | "removeItem">, open: boolean): void {
  if (open) storage.setItem(OPEN_KEY, OPEN_VALUE);
  else storage.removeItem(OPEN_KEY);
}


export type SideSection = SidePanelSection;

const SECTION_KEY = "krad-web-side-section";
const DEFAULT_SECTION: SideSection = "explorer";

export function readSideSection(storage: Pick<Storage, "getItem">): SideSection {
  const stored = storage.getItem(SECTION_KEY);
  return isSidePanelSection(stored) ? stored : DEFAULT_SECTION;
}

export function writeSideSection(storage: Pick<Storage, "setItem">, section: SideSection): void {
  storage.setItem(SECTION_KEY, section);
}
