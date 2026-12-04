import { describe, expect, it } from "vitest";
import type { ChatMessage } from "../protocol/ChatMessage";
import {
  bookmarkedIndexes,
  bookmarkKey,
  bookmarksOf,
  hasBookmark,
  parseBookmarks,
  readBookmarks,
  toggleBookmark,
  turnPrint,
  writeBookmarks,
  type BookmarkStorage,
} from "./chatBookmarks";

function message(speaker: "user" | "assistant", text: string, images: string[] = []): ChatMessage {
  return {
    speaker,
    text,
    parts: [],
    error: null,
    running: false,
    mentions: images.map((path) => ({ Image: { path, format: "png" } })),
    checklist: null,
    rewind: null,
    tool_outputs: {},
  };
}

function memory(initial: Record<string, string> = {}): BookmarkStorage {
  const values = new Map(Object.entries(initial));
  return {
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => void values.set(key, value),
    removeItem: (key) => void values.delete(key),
  };
}

describe("chat bookmarks", () => {
  it("prints the same question the same way, with images included", () => {
    expect(turnPrint(message("user", "  hello "))).toBe(turnPrint(message("user", "hello")));
    expect(turnPrint(message("user", "hello"))).not.toBe(turnPrint(message("user", "hello there")));
    expect(turnPrint(message("user", "", ["/r/a.png"]))).toBe(turnPrint(message("user", "", ["/r/a.png"])));
  });

  it("returns no print for a message with neither text nor images", () => {
    expect(turnPrint(message("user", "   "))).toBeNull();
  });

  it("maps questions to questions and answers to the latest question", () => {
    const marks = bookmarksOf([
      message("assistant", "opening"),
      message("user", "first"),
      message("assistant", "reply"),
      message("user", "first"),
      message("assistant", "again"),
      message("user", "   "),
      message("assistant", "loose"),
    ]);
    expect(marks[0]).toBeNull();
    expect(marks[1]).toMatchObject({ side: "Question", repeat: 0 });
    expect(marks[2]).toMatchObject({ side: "Answer", repeat: 0, turn: marks[1]?.turn });
    expect(marks[3]).toMatchObject({ side: "Question", repeat: 1 });
    expect(marks[4]).toMatchObject({ side: "Answer", repeat: 1 });
    expect(marks[5]).toBeNull();
    expect(marks[6]).toBeNull();
  });

  it("toggles a bookmark on and off", () => {
    const bookmark = { turn: 12, repeat: 0, side: "Question" as const };
    const once = toggleBookmark([], bookmark);
    expect(hasBookmark(once, bookmark)).toBe(true);
    expect(toggleBookmark(once, bookmark)).toEqual([]);
  });

  it("finds bookmarked message positions", () => {
    const messages = [message("user", "first"), message("assistant", "reply"), message("user", "second")];
    const first = bookmarksOf(messages)[0];
    expect(first).not.toBeNull();
    expect(bookmarkedIndexes(messages, first ? [first] : [])).toEqual([0]);
  });

  it("reads only well formed stored bookmarks", () => {
    expect(parseBookmarks("nope")).toEqual([]);
    expect(parseBookmarks(JSON.stringify({}))).toEqual([]);
    expect(
      parseBookmarks(
        JSON.stringify([
          { turn: 1.5, repeat: 0, side: "Question" },
          { turn: 2, repeat: -1, side: "Answer" },
          { turn: 3, repeat: 0, side: "Sideways" },
          { turn: 4, repeat: 2, side: "Answer" },
        ]),
      ),
    ).toEqual([{ turn: 4, repeat: 2, side: "Answer" }]);
  });

  it("round trips bookmarks through storage and clears empty lists", () => {
    const storage = memory();
    const key = bookmarkKey("local", "main", 3);
    expect(key).toBe("krad-web-bookmarks:local|main|3");
    writeBookmarks(storage, key, [{ turn: 7, repeat: 0, side: "Question" }]);
    expect(readBookmarks(storage, key)).toEqual([{ turn: 7, repeat: 0, side: "Question" }]);
    writeBookmarks(storage, key, []);
    expect(readBookmarks(storage, key)).toEqual([]);
  });

  it("survives storage that throws", () => {
    const broken: BookmarkStorage = {
      getItem: () => {
        throw new Error("no");
      },
      setItem: () => {
        throw new Error("no");
      },
      removeItem: () => {
        throw new Error("no");
      },
    };
    expect(readBookmarks(broken, "key")).toEqual([]);
    expect(() => writeBookmarks(broken, "key", [])).not.toThrow();
  });
});
