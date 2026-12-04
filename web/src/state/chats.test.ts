import { describe, expect, it } from "vitest";
import type { ChatImage } from "../protocol/ChatImage";
import type { ChatMessage } from "../protocol/ChatMessage";
import type { ChatState } from "../protocol/ChatState";
import { attachImage, clearImages, harnessSwitchable, type ChatView } from "./chats";

const idle = { working: false, earlier: false } as ChatState;

describe("switching a chat's harness", () => {
  it("is allowed only on a fresh, idle chat of this computer's runtime", () => {
    const fresh = { state: idle, from: 0, messages: [] };
    expect(harnessSwitchable("local", fresh)).toBe(true);
    expect(harnessSwitchable("runner:1", fresh)).toBe(false);
    expect(harnessSwitchable("local", { ...fresh, messages: [{} as ChatMessage] })).toBe(false);
    expect(harnessSwitchable("local", { ...fresh, from: 4 })).toBe(false);
    expect(harnessSwitchable("local", { ...fresh, state: { ...idle, working: true } })).toBe(false);
    expect(harnessSwitchable("local", { ...fresh, state: { ...idle, earlier: true } })).toBe(false);
  });
});

describe("attached images", () => {
  const chat: ChatView = { chat: { environment: "main", terminal: 1 }, state: undefined, from: 0, messages: [], asks: [], attached: [] };
  const png: ChatImage = { path: "/r/a.png", format: "png" };
  const jpeg: ChatImage = { path: "/r/b.jpg", format: "jpeg" };

  it("adds an image once and clears them all", () => {
    const once = attachImage(chat, png);
    const twice = attachImage(once, png);
    expect(twice.attached).toEqual([png]);
    expect(attachImage(twice, jpeg).attached).toEqual([png, jpeg]);
    expect(clearImages(attachImage(twice, jpeg)).attached).toEqual([]);
    expect(clearImages(chat)).toBe(chat);
  });
});
