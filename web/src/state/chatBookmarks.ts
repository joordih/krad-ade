import type { Bookmark } from "../protocol/Bookmark";
import type { ChatBookmarks } from "../protocol/ChatBookmarks";
import type { ChatMessage } from "../protocol/ChatMessage";
import type { Mention } from "../protocol/Mention";
import type { TurnPrint } from "../protocol/TurnPrint";

export type BookmarkStorage = Pick<Storage, "getItem" | "setItem" | "removeItem">;

const STORAGE_PREFIX = "krad-web-bookmarks:";
const KEY_SEPARATOR = "|";
const HASH_OFFSET = 2_166_136_261;
const HASH_PRIME = 16_777_619;
const IMAGE_SEPARATOR = "\u0000";
const QUESTION_SIDE = "Question";
const ANSWER_SIDE = "Answer";

export function bookmarkKey(runtime: string, environment: string, terminal: number): string {
  return `${STORAGE_PREFIX}${runtime}${KEY_SEPARATOR}${environment}${KEY_SEPARATOR}${terminal}`;
}

export function bookmarkStorage(): BookmarkStorage | undefined {
  try {
    return typeof localStorage === "undefined" ? undefined : localStorage;
  } catch {
    return undefined;
  }
}

function imagePaths(mentions: readonly Mention[]): string[] {
  return mentions.flatMap((mention) => ("Image" in mention ? [mention.Image.path] : []));
}

function fingerprint(text: string): TurnPrint {
  let hash = HASH_OFFSET;
  for (let at = 0; at < text.length; at += 1) {
    hash ^= text.charCodeAt(at);
    hash = Math.imul(hash, HASH_PRIME);
  }
  return hash >>> 0;
}

export function turnPrint(message: ChatMessage): TurnPrint | null {
  const text = message.text.trim();
  const images = imagePaths(message.mentions).sort();
  if (!text && images.length === 0) return null;
  return fingerprint(`${text}${IMAGE_SEPARATOR}${images.join(IMAGE_SEPARATOR)}`);
}

export function bookmarksOf(messages: readonly ChatMessage[]): (Bookmark | null)[] {
  const repeats = new Map<TurnPrint, number>();
  let current: { turn: TurnPrint; repeat: number } | null = null;
  return messages.map((message) => {
    if (message.speaker === "user") {
      const turn = turnPrint(message);
      if (turn === null) {
        current = null;
        return null;
      }
      const repeat = repeats.get(turn) ?? 0;
      repeats.set(turn, repeat + 1);
      current = { turn, repeat };
      return { turn, repeat, side: QUESTION_SIDE };
    }
    if (!current) return null;
    return { turn: current.turn, repeat: current.repeat, side: ANSWER_SIDE };
  });
}

export function sameBookmark(left: Bookmark, right: Bookmark): boolean {
  return left.turn === right.turn && left.repeat === right.repeat && left.side === right.side;
}

export function hasBookmark(bookmarks: readonly Bookmark[], bookmark: Bookmark): boolean {
  return bookmarks.some((known) => sameBookmark(known, bookmark));
}

export function toggleBookmark(bookmarks: readonly Bookmark[], bookmark: Bookmark): ChatBookmarks {
  return hasBookmark(bookmarks, bookmark)
    ? bookmarks.filter((known) => !sameBookmark(known, bookmark))
    : [...bookmarks, bookmark];
}

export function bookmarkedIndexes(messages: readonly ChatMessage[], bookmarks: readonly Bookmark[]): number[] {
  return bookmarksOf(messages).flatMap((bookmark, index) =>
    bookmark !== null && hasBookmark(bookmarks, bookmark) ? [index] : [],
  );
}

export function parseBookmarks(text: string | null): ChatBookmarks {
  if (!text) return [];
  try {
    const parsed: unknown = JSON.parse(text);
    if (!Array.isArray(parsed)) return [];
    return parsed.flatMap((value) => {
      if (typeof value !== "object" || value === null) return [];
      const record = value as Record<string, unknown>;
      if (typeof record.turn !== "number" || !Number.isInteger(record.turn) || record.turn < 0) return [];
      if (typeof record.repeat !== "number" || !Number.isInteger(record.repeat) || record.repeat < 0) return [];
      if (record.side !== QUESTION_SIDE && record.side !== ANSWER_SIDE) return [];
      return [{ turn: record.turn, repeat: record.repeat, side: record.side }];
    });
  } catch {
    return [];
  }
}

export function readBookmarks(storage: BookmarkStorage | undefined, key: string): ChatBookmarks {
  if (!storage) return [];
  try {
    return parseBookmarks(storage.getItem(key));
  } catch {
    return [];
  }
}

export function writeBookmarks(storage: BookmarkStorage | undefined, key: string, bookmarks: ChatBookmarks): void {
  if (!storage) return;
  try {
    if (bookmarks.length === 0) storage.removeItem(key);
    else storage.setItem(key, JSON.stringify(bookmarks));
  } catch {
    return;
  }
}
