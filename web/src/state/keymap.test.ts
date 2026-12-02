import { describe, expect, it } from "vitest";
import { isMacPlatform, isTextEntry, shortcutFor, shortcutHint, type ShortcutAction, type ShortcutEvent } from "./keymap";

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

  it("dismisses with escape", () => {
    expect(shortcutFor(key("Escape"), true)).toBe("dismiss");
    expect(shortcutFor(key("Escape"), false)).toBe("dismiss");
    expect(shortcutFor(key("Escape", { shiftKey: true }), true)).toBeUndefined();
  });
});

describe("text entry focus", () => {
  it("suppresses editing shortcuts but keeps palette and escape", () => {
    expect(shortcutFor(key("KeyT", { metaKey: true }), true, true)).toBeUndefined();
    expect(shortcutFor(key("KeyB", { metaKey: true, altKey: true }), true, true)).toBeUndefined();
    expect(shortcutFor(key("KeyJ", { metaKey: true, shiftKey: true }), true, true)).toBeUndefined();
    expect(shortcutFor(key("KeyK", { metaKey: true }), true, true)).toBe("palette");
    expect(shortcutFor(key("KeyO", { metaKey: true, shiftKey: true }), true, true)).toBe("quick-open");
    expect(shortcutFor(key("Escape"), true, true)).toBe("dismiss");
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
    ["toggle-panel", "⌥⌘B", "Ctrl+Alt+B"],
    ["toggle-sidebar", "⌃⌘S", "Ctrl+Shift+B"],
  ];

  it("follows the desktop keymap", () => {
    for (const [action, mac, other] of cases) {
      expect(shortcutHint(action, true)).toBe(mac);
      expect(shortcutHint(action, false)).toBe(other);
    }
  });
});
