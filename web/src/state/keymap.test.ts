import { describe, expect, it } from "vitest";
import {
  isMacPlatform,
  isTextEntry,
  shortcutFor,
  shortcutHint,
  tabSlotFor,
  tabSlotHint,
  type ShortcutAction,
  type ShortcutEvent,
} from "./keymap";

function key(code: string, modifiers: Partial<ShortcutEvent> = {}): ShortcutEvent {
  return {
    code,
    key: code,
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    ...modifiers,
  };
}

describe("platform detection", () => {
  it("recognises apple platforms", () => {
    expect(isMacPlatform("MacIntel")).toBe(true);
    expect(isMacPlatform("iPhone")).toBe(true);
    expect(isMacPlatform("iPad")).toBe(true);
    expect(isMacPlatform("Win32")).toBe(false);
    expect(isMacPlatform("Linux x86_64")).toBe(false);
  });
});

describe("shortcut matching", () => {
  it("opens the palette with the desktop chords on each platform", () => {
    expect(shortcutFor(key("KeyK", { metaKey: true }), true)).toBe("palette");
    expect(shortcutFor(key("KeyP", { metaKey: true, shiftKey: true }), true)).toBe("palette");
    expect(shortcutFor(key("KeyK", { ctrlKey: true }), false)).toBe("palette");
    expect(shortcutFor(key("KeyP", { ctrlKey: true, shiftKey: true }), false)).toBe("palette");
  });

  it("maps quick open to the palette on both platforms", () => {
    expect(shortcutFor(key("KeyO", { metaKey: true, shiftKey: true }), true)).toBe("quick-open");
    expect(shortcutFor(key("KeyN", { ctrlKey: true, shiftKey: true }), false)).toBe("quick-open");
  });

  it("requires exact modifiers", () => {
    expect(shortcutFor(key("KeyK", { metaKey: true, shiftKey: true }), true)).toBeUndefined();
    expect(shortcutFor(key("KeyK", { ctrlKey: true }), true)).toBeUndefined();
    expect(shortcutFor(key("KeyT", { metaKey: true, ctrlKey: true }), true)).toBeUndefined();
    expect(shortcutFor(key("KeyB", { metaKey: true, altKey: true, shiftKey: true }), true)).toBeUndefined();
  });

  it("jumps to the next waiting agent", () => {
    expect(shortcutFor(key("KeyJ", { metaKey: true, shiftKey: true }), true)).toBe("next-attention");
    expect(shortcutFor(key("KeyJ", { ctrlKey: true, shiftKey: true }), false)).toBe("next-attention");
    expect(shortcutFor(key("KeyJ", { ctrlKey: true, shiftKey: true }), true)).toBeUndefined();
  });

  it("starts a session and toggles panel or sidebar", () => {
    expect(shortcutFor(key("KeyT", { metaKey: true }), true)).toBe("new-session");
    expect(shortcutFor(key("KeyT", { ctrlKey: true }), false)).toBe("new-session");
    expect(shortcutFor(key("KeyB", { metaKey: true, altKey: true }), true)).toBe("toggle-panel");
    expect(shortcutFor(key("KeyB", { ctrlKey: true, altKey: true }), false)).toBe("toggle-panel");
    expect(shortcutFor(key("KeyS", { metaKey: true, ctrlKey: true }), true)).toBe("toggle-sidebar");
    expect(shortcutFor(key("KeyB", { ctrlKey: true, shiftKey: true }), false)).toBe("toggle-sidebar");
  });

  it("opens settings on the desktop chord", () => {
    expect(shortcutFor(key("Comma", { metaKey: true }), true)).toBe("settings");
    expect(shortcutFor(key("Comma", { ctrlKey: true }), false)).toBe("settings");
    expect(shortcutFor(key("Comma", { metaKey: true, shiftKey: true }), true)).toBeUndefined();
  });

  it("toggles the shell views without touching browser chords", () => {
    expect(shortcutFor(key("KeyN", { ctrlKey: true, altKey: true }), true)).toBe("notes");
    expect(shortcutFor(key("KeyK", { ctrlKey: true, altKey: true }), true)).toBe("kraddies");
    expect(shortcutFor(key("KeyR", { ctrlKey: true, altKey: true }), false)).toBe("review");
    expect(shortcutFor(key("KeyC", { ctrlKey: true, altKey: true }), false)).toBe("cloud");
    expect(shortcutFor(key("KeyV", { ctrlKey: true, altKey: true }), true)).toBe("variants");
    expect(shortcutFor(key("KeyA", { ctrlKey: true, altKey: true }), true)).toBe("archive");
  });

  it("toggles the attention inbox without using the archive chord", () => {
    expect(shortcutFor(key("KeyA", { metaKey: true, altKey: true }), true)).toBe("attention-inbox");
    expect(shortcutFor(key("KeyA", { ctrlKey: true, shiftKey: true }), false)).toBe("attention-inbox");
    expect(shortcutFor(key("KeyA", { ctrlKey: true, altKey: true }), false)).toBe("archive");
    expect(shortcutFor(key("KeyA", { ctrlKey: true, shiftKey: true }), true)).toBeUndefined();
  });

  it("opens search and activity in the side panel", () => {
    expect(shortcutFor(key("KeyF", { metaKey: true, shiftKey: true }), true)).toBe("find-in-files");
    expect(shortcutFor(key("KeyF", { ctrlKey: true, altKey: true }), false)).toBe("find-in-files");
    expect(shortcutFor(key("KeyE", { metaKey: true, shiftKey: true }), true)).toBe("toggle-activity");
    expect(shortcutFor(key("KeyE", { ctrlKey: true, shiftKey: true }), false)).toBe("toggle-activity");
    expect(shortcutFor(key("KeyF", { metaKey: true }), true)).toBeUndefined();
    expect(shortcutFor(key("KeyE", { metaKey: true }), true)).toBeUndefined();
  });

  it("splits a pane and opens a chat with browser-safe chords", () => {
    expect(shortcutFor(key("KeyD", { metaKey: true }), true)).toBe("split-pane");
    expect(shortcutFor(key("KeyD", { ctrlKey: true, shiftKey: true }), false)).toBe("split-pane");
    expect(shortcutFor(key("KeyN", { metaKey: true, altKey: true }), true)).toBe("new-chat");
    expect(shortcutFor(key("KeyT", { ctrlKey: true, shiftKey: true }), false)).toBe("new-chat");
    expect(shortcutFor(key("KeyN", { ctrlKey: true, altKey: true }), false)).toBe("notes");
    expect(shortcutFor(key("KeyT", { ctrlKey: true }), false)).toBe("new-session");
  });

  it("scales text and walks navigation history", () => {
    expect(shortcutFor(key("Equal", { metaKey: true, altKey: true }), true)).toBe("text-larger");
    expect(shortcutFor(key("Minus", { metaKey: true, altKey: true }), true)).toBe("text-smaller");
    expect(shortcutFor(key("Digit0", { metaKey: true, altKey: true }), true)).toBe("text-reset");
    expect(shortcutFor(key("Equal", { ctrlKey: true, altKey: true }), false)).toBe("text-larger");
    expect(shortcutFor(key("Minus", { ctrlKey: true, altKey: true }), false)).toBe("text-smaller");
    expect(shortcutFor(key("Digit0", { ctrlKey: true, altKey: true }), false)).toBe("text-reset");
    expect(shortcutFor(key("Minus", { ctrlKey: true }), true)).toBe("navigate-back");
    expect(shortcutFor(key("Minus", { ctrlKey: true, shiftKey: true }), true)).toBe("navigate-forward");
    expect(shortcutFor(key("ArrowLeft", { altKey: true }), false)).toBe("navigate-back");
    expect(shortcutFor(key("ArrowRight", { altKey: true }), false)).toBe("navigate-forward");
    expect(shortcutFor(key("ArrowLeft", { altKey: true }), true)).toBeUndefined();
  });

  it("dismisses with escape", () => {
    expect(shortcutFor(key("Escape"), true)).toBe("dismiss");
    expect(shortcutFor(key("Escape"), false)).toBe("dismiss");
    expect(shortcutFor(key("Escape", { shiftKey: true }), true)).toBeUndefined();
  });
});

describe("tab slots", () => {
  it("counts alt and a digit without stealing browser tab chords", () => {
    expect(tabSlotFor(key("Digit1", { altKey: true }))).toBe(1);
    expect(tabSlotFor(key("Digit9", { altKey: true }))).toBe(9);
    expect(tabSlotFor(key("Digit0", { altKey: true }))).toBeUndefined();
    expect(tabSlotFor(key("Digit2", { metaKey: true, altKey: true }))).toBeUndefined();
    expect(tabSlotFor(key("Digit2", { ctrlKey: true, altKey: true }))).toBeUndefined();
    expect(tabSlotFor(key("Digit2", { altKey: true, shiftKey: true }))).toBeUndefined();
    expect(tabSlotFor(key("Digit2"))).toBeUndefined();
  });
});

describe("text entry focus", () => {
  it("suppresses editing shortcuts but keeps palette and escape", () => {
    expect(shortcutFor(key("KeyT", { metaKey: true }), true, true)).toBeUndefined();
    expect(shortcutFor(key("KeyB", { metaKey: true, altKey: true }), true, true)).toBeUndefined();
    expect(shortcutFor(key("KeyJ", { metaKey: true, shiftKey: true }), true, true)).toBeUndefined();
    expect(shortcutFor(key("KeyN", { ctrlKey: true, altKey: true }), true, true)).toBeUndefined();
    expect(shortcutFor(key("KeyT", { ctrlKey: true, shiftKey: true }), false, true)).toBeUndefined();
    expect(shortcutFor(key("KeyD", { metaKey: true }), true, true)).toBeUndefined();
    expect(shortcutFor(key("ArrowLeft", { altKey: true }), false, true)).toBeUndefined();
    expect(shortcutFor(key("KeyK", { metaKey: true }), true, true)).toBe("palette");
    expect(shortcutFor(key("KeyO", { metaKey: true, shiftKey: true }), true, true)).toBe("quick-open");
    expect(shortcutFor(key("Escape"), true, true)).toBe("dismiss");
    expect(shortcutFor(key("Equal", { metaKey: true, altKey: true }), true, true)).toBe("text-larger");
    expect(shortcutFor(key("Minus", { metaKey: true, altKey: true }), true, true)).toBe("text-smaller");
    expect(shortcutFor(key("Digit0", { metaKey: true, altKey: true }), true, true)).toBe("text-reset");
  });

  it("detects inputs, textareas and editable content", () => {
    expect(isTextEntry({ tagName: "INPUT" } as unknown as EventTarget)).toBe(true);
    expect(isTextEntry({ tagName: "textarea" } as unknown as EventTarget)).toBe(true);
    expect(isTextEntry({ tagName: "SELECT" } as unknown as EventTarget)).toBe(true);
    expect(isTextEntry({ tagName: "DIV", isContentEditable: true } as unknown as EventTarget)).toBe(true);
    expect(isTextEntry({ tagName: "DIV", getAttribute: () => "textbox" } as unknown as EventTarget)).toBe(true);
    expect(isTextEntry({ tagName: "DIV", isContentEditable: false } as unknown as EventTarget)).toBe(false);
    expect(isTextEntry(null)).toBe(false);
  });
});

describe("shortcut hints", () => {
  const cases: Array<[ShortcutAction, string, string]> = [
    ["palette", "⌘K", "Ctrl+K"],
    ["quick-open", "⇧⌘O", "Ctrl+Shift+N"],
    ["dismiss", "esc", "esc"],
    ["next-attention", "⌘⇧J", "Ctrl+Shift+J"],
    ["new-session", "⌘T", "Ctrl+T"],
    ["settings", "⌘,", "Ctrl+,"],
    ["toggle-panel", "⌥⌘B", "Ctrl+Alt+B"],
    ["toggle-sidebar", "⌃⌘S", "Ctrl+Shift+B"],
    ["notes", "⌃⌥N", "Ctrl+Alt+N"],
    ["kraddies", "⌃⌥K", "Ctrl+Alt+K"],
    ["review", "⌃⌥R", "Ctrl+Alt+R"],
    ["cloud", "⌃⌥C", "Ctrl+Alt+C"],
    ["variants", "⌃⌥V", "Ctrl+Alt+V"],
    ["archive", "⌃⌥A", "Ctrl+Alt+A"],
    ["attention-inbox", "⌥⌘A", "Ctrl+Shift+A"],
    ["find-in-files", "⇧⌘F", "Ctrl+Alt+F"],
    ["toggle-activity", "⇧⌘E", "Ctrl+Shift+E"],
    ["split-pane", "⌘D", "Ctrl+Shift+D"],
    ["new-chat", "⌥⌘N", "Ctrl+Shift+T"],
    ["text-larger", "⌥⌘=", "Ctrl+Alt+="],
    ["text-smaller", "⌥⌘-", "Ctrl+Alt+-"],
    ["text-reset", "⌥⌘0", "Ctrl+Alt+0"],
    ["navigate-back", "⌃-", "Alt+←"],
    ["navigate-forward", "⌃⇧-", "Alt+→"],
  ];

  it("follows the desktop keymap", () => {
    for (const [action, mac, other] of cases) {
      expect(shortcutHint(action, true)).toBe(mac);
      expect(shortcutHint(action, false)).toBe(other);
    }
  });

  it("describes the tab slots", () => {
    expect(tabSlotHint(true)).toBe("⌥1…9");
    expect(tabSlotHint(false)).toBe("Alt+1…9");
  });
});
