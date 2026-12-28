import type { ChatMessage } from "../protocol/ChatMessage";
import type { SerdeSystemTime } from "../protocol/SerdeSystemTime";
import type { ChatKey, Chats, ChatView } from "./chats";

export type Turn = { since?: number; until?: number; line: string };

export type Turns = Record<ChatKey, Turn>;

const MAX_LINE_CHARS = 160;
const MS_PER_SECOND = 1000;
const NANOS_PER_MS = 1_000_000;
const NEW_TURN: Turn = { line: "" };

function millisOf(time: SerdeSystemTime): number {
  return time.secs_since_epoch * MS_PER_SECOND + Math.floor(time.nanos_since_epoch / NANOS_PER_MS);
}

export function answerLine(messages: readonly ChatMessage[]): string | undefined {
  for (let index = messages.length - 1; index >= 0; index -= 1) {
    const message = messages[index];
    if (!message || message.speaker !== "assistant" || message.running) continue;
    const line = message.text
      .split("\n")
      .map((known) => known.trim())
      .find((known) => known.length > 0);
    if (line) return Array.from(line).slice(0, MAX_LINE_CHARS).join("");
  }
  return undefined;
}

export function endedTurn(turn: Turn, now: number): Turn {
  return turn.since === undefined || turn.until !== undefined ? turn : { ...turn, until: now };
}

export function followedTurn(known: Turn | undefined, chat: Pick<ChatView, "state" | "messages">, now: number): Turn {
  const turn = { ...(known ?? NEW_TURN), line: answerLine(chat.messages) ?? known?.line ?? "" };
  if (!chat.state) return turn;
  if (!chat.state.working) return endedTurn(turn, now);
  const running = turn.until === undefined ? turn.since : undefined;
  const since = chat.state.working_since ? millisOf(chat.state.working_since) : (running ?? now);
  return { since, line: turn.line };
}

export function cutTurn(turn: Turn, chat: Pick<ChatView, "from" | "messages">, len: number): Turn {
  const at = Math.max(len - chat.from, 0);
  const kept = answerLine(chat.messages.slice(0, at));
  const unloadedAnswer = chat.from > 0 && len >= chat.from && answerLine(chat.messages.slice(at)) === undefined;
  return { ...turn, line: kept ?? (unloadedAnswer ? turn.line : "") };
}

export function resumedTurns(chats: Chats, known: Turns, now: number): Turns {
  const turns = Object.fromEntries(
    Object.entries(known).map(([key, turn]) => [key, turn.until === undefined ? { line: turn.line } : turn]),
  );
  for (const [key, chat] of Object.entries(chats)) {
    turns[key] = followedTurn({ ...turns[key], line: "" }, chat, now);
  }
  return turns;
}
