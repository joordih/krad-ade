export type ShortcutAction =
  | "palette"
  | "quick-open"
  | "dismiss"
  | "next-attention"
  | "new-session"
  | "toggle-panel"
  | "toggle-sidebar"
  | "settings"
  | "notes"
  | "kraddies"
  | "review"
  | "cloud"
  | "variants"
  | "archive"
  | "attention-inbox"
  | "find-in-files"
  | "toggle-activity"
  | "split-pane"
  | "new-chat"
  | "text-larger"
  | "text-smaller"
  | "text-reset"
  | "navigate-back"
  | "navigate-forward";

export type ShortcutEvent = Pick<KeyboardEvent, "code" | "metaKey" | "ctrlKey" | "altKey" | "shiftKey"> & { key?: string };

type Chord = {
  code: string;
  meta?: boolean;
  ctrl?: boolean;
  alt?: boolean;
  shift?: boolean;
};

type Binding = {
  action: ShortcutAction;
  mac: readonly Chord[];
  other: readonly Chord[];
  macHint: string;
  otherHint: string;
};

const MAC_PLATFORM = /mac|iphone|ipad/i;
const TAB_SLOT_CODES = ["Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9"];

export const TOGGLE_PANEL_EVENT = "krad-web:toggle-panel";
export const NEW_CHAT_EVENT = "krad-web:new-chat";
export const SPLIT_PANE_EVENT = "krad-web:split-pane";

const VIEW_CHORDS: readonly Chord[] = [
  { code: "KeyN", ctrl: true, alt: true },
  { code: "KeyK", ctrl: true, alt: true },
  { code: "KeyR", ctrl: true, alt: true },
  { code: "KeyC", ctrl: true, alt: true },
  { code: "KeyV", ctrl: true, alt: true },
  { code: "KeyA", ctrl: true, alt: true },
];

const BINDINGS: readonly Binding[] = [
  {
    action: "palette",
    mac: [{ code: "KeyK", meta: true }, { code: "KeyP", meta: true, shift: true }],
    other: [{ code: "KeyK", ctrl: true }, { code: "KeyP", ctrl: true, shift: true }],
    macHint: "⌘K",
    otherHint: "Ctrl+K",
  },
  {
    action: "quick-open",
    mac: [{ code: "KeyO", meta: true, shift: true }],
    other: [{ code: "KeyN", ctrl: true, shift: true }],
    macHint: "⇧⌘O",
    otherHint: "Ctrl+Shift+N",
  },
  {
    action: "dismiss",
    mac: [{ code: "Escape" }],
    other: [{ code: "Escape" }],
    macHint: "esc",
    otherHint: "esc",
  },
  {
    action: "next-attention",
    mac: [{ code: "KeyJ", meta: true, shift: true }],
    other: [{ code: "KeyJ", ctrl: true, shift: true }],
    macHint: "⌘⇧J",
    otherHint: "Ctrl+Shift+J",
  },
  {
    action: "new-session",
    mac: [{ code: "KeyT", meta: true }],
    other: [{ code: "KeyT", ctrl: true }],
    macHint: "⌘T",
    otherHint: "Ctrl+T",
  },
  {
    action: "settings",
    mac: [{ code: "Comma", meta: true }],
    other: [{ code: "Comma", ctrl: true }],
    macHint: "⌘,",
    otherHint: "Ctrl+,",
  },
  {
    action: "toggle-panel",
    mac: [{ code: "KeyB", meta: true, alt: true }],
    other: [{ code: "KeyB", ctrl: true, alt: true }],
    macHint: "⌥⌘B",
    otherHint: "Ctrl+Alt+B",
  },
  {
    action: "toggle-sidebar",
    mac: [{ code: "KeyS", meta: true, ctrl: true }],
    other: [{ code: "KeyB", ctrl: true, shift: true }],
    macHint: "⌃⌘S",
    otherHint: "Ctrl+Shift+B",
  },
  {
    action: "notes",
    mac: [VIEW_CHORDS[0]!],
    other: [VIEW_CHORDS[0]!],
    macHint: "⌃⌥N",
    otherHint: "Ctrl+Alt+N",
  },
  {
    action: "kraddies",
    mac: [VIEW_CHORDS[1]!],
    other: [VIEW_CHORDS[1]!],
    macHint: "⌃⌥K",
    otherHint: "Ctrl+Alt+K",
  },
  {
    action: "review",
    mac: [VIEW_CHORDS[2]!],
    other: [VIEW_CHORDS[2]!],
    macHint: "⌃⌥R",
    otherHint: "Ctrl+Alt+R",
  },
  {
    action: "cloud",
    mac: [VIEW_CHORDS[3]!],
    other: [VIEW_CHORDS[3]!],
    macHint: "⌃⌥C",
    otherHint: "Ctrl+Alt+C",
  },
  {
    action: "variants",
    mac: [VIEW_CHORDS[4]!],
    other: [VIEW_CHORDS[4]!],
    macHint: "⌃⌥V",
    otherHint: "Ctrl+Alt+V",
  },
  {
    action: "archive",
    mac: [VIEW_CHORDS[5]!],
    other: [VIEW_CHORDS[5]!],
    macHint: "⌃⌥A",
    otherHint: "Ctrl+Alt+A",
  },
  {
    action: "attention-inbox",
    mac: [{ code: "KeyA", meta: true, alt: true }],
    other: [{ code: "KeyA", ctrl: true, shift: true }],
    macHint: "⌥⌘A",
    otherHint: "Ctrl+Shift+A",
  },
  {
    action: "find-in-files",
    mac: [{ code: "KeyF", meta: true, shift: true }],
    other: [{ code: "KeyF", ctrl: true, alt: true }],
    macHint: "⇧⌘F",
    otherHint: "Ctrl+Alt+F",
  },
  {
    action: "toggle-activity",
    mac: [{ code: "KeyE", meta: true, shift: true }],
    other: [{ code: "KeyE", ctrl: true, shift: true }],
    macHint: "⇧⌘E",
    otherHint: "Ctrl+Shift+E",
  },
  {
    action: "split-pane",
    mac: [{ code: "KeyD", meta: true }],
    other: [{ code: "KeyD", ctrl: true, shift: true }],
    macHint: "⌘D",
    otherHint: "Ctrl+Shift+D",
  },
  {
    action: "new-chat",
    mac: [{ code: "KeyN", meta: true, alt: true }],
    other: [{ code: "KeyT", ctrl: true, shift: true }],
    macHint: "⌥⌘N",
    otherHint: "Ctrl+Shift+T",
  },
  {
    action: "text-larger",
    mac: [{ code: "Equal", meta: true, alt: true }],
    other: [{ code: "Equal", ctrl: true, alt: true }],
    macHint: "⌥⌘=",
    otherHint: "Ctrl+Alt+=",
  },
  {
    action: "text-smaller",
    mac: [{ code: "Minus", meta: true, alt: true }],
    other: [{ code: "Minus", ctrl: true, alt: true }],
    macHint: "⌥⌘-",
    otherHint: "Ctrl+Alt+-",
  },
  {
    action: "text-reset",
    mac: [{ code: "Digit0", meta: true, alt: true }],
    other: [{ code: "Digit0", ctrl: true, alt: true }],
    macHint: "⌥⌘0",
    otherHint: "Ctrl+Alt+0",
  },
  {
    action: "navigate-back",
    mac: [{ code: "Minus", ctrl: true }],
    other: [{ code: "ArrowLeft", alt: true }],
    macHint: "⌃-",
    otherHint: "Alt+←",
  },
  {
    action: "navigate-forward",
    mac: [{ code: "Minus", ctrl: true, shift: true }],
    other: [{ code: "ArrowRight", alt: true }],
    macHint: "⌃⇧-",
    otherHint: "Alt+→",
  },
];

const TEXT_ENTRY_ACTIONS: ReadonlySet<ShortcutAction> = new Set([
  "palette",
  "quick-open",
  "dismiss",
  "text-larger",
  "text-smaller",
  "text-reset",
]);

export function isMacPlatform(platform: string): boolean {
  return MAC_PLATFORM.test(platform);
}

function pressed(event: ShortcutEvent, chord: Chord): boolean {
  return (
    event.code === chord.code &&
    event.metaKey === (chord.meta ?? false) &&
    event.ctrlKey === (chord.ctrl ?? false) &&
    event.altKey === (chord.alt ?? false) &&
    event.shiftKey === (chord.shift ?? false)
  );
}

export type FocusTarget = {
  tagName?: string;
  isContentEditable?: boolean;
  getAttribute?: (name: string) => string | null;
};

export function isTextEntry(target: EventTarget | null): boolean {
  if (!target || typeof target !== "object") return false;
  const element = target as FocusTarget;
  const tag = element.tagName?.toUpperCase();
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return true;
  if (element.isContentEditable) return true;
  return element.getAttribute?.("role") === "textbox";
}

export function shortcutFor(event: ShortcutEvent, mac: boolean, editable = false): ShortcutAction | undefined {
  for (const binding of BINDINGS) {
    const chords = mac ? binding.mac : binding.other;
    if (!chords.some((chord) => pressed(event, chord))) continue;
    return editable && !TEXT_ENTRY_ACTIONS.has(binding.action) ? undefined : binding.action;
  }
  return undefined;
}

export function tabSlotFor(event: ShortcutEvent): number | undefined {
  if (!event.altKey || event.metaKey || event.ctrlKey || event.shiftKey) return undefined;
  const index = TAB_SLOT_CODES.indexOf(event.code);
  return index < 0 ? undefined : index + 1;
}

export function shortcutHint(action: ShortcutAction, mac: boolean): string {
  const binding = BINDINGS.find((candidate) => candidate.action === action);
  if (!binding) return "";
  return mac ? binding.macHint : binding.otherHint;
}

export function tabSlotHint(mac: boolean): string {
  return mac ? "⌥1…9" : "Alt+1…9";
}
