import { describe, expect, it } from "vitest";
import type { ChatMessage } from "../protocol/ChatMessage";
import type { ChatState } from "../protocol/ChatState";
import { answerLine, cutTurn, followedTurn, resumedTurns } from "./turns";

const NOW = 100_000;

function said(text: string, running = false): ChatMessage {
  return {
    speaker: "assistant",
    text,
    parts: [{ text }],
    error: null,
    running,
    mentions: [],
    checklist: null,
    rewind: null,
    tool_outputs: {},
  };
}

function state(working: boolean, since: number | null = null): ChatState {
  return { working, working_since: since === null ? null : { secs_since_epoch: since, nanos_since_epoch: 0 } } as ChatState;
}

describe("the turns of a chat", () => {
  it("runs from the time the runtime reports until the chat stops", () => {
    const running = followedTurn(undefined, { state: state(true, 40), messages: [] }, NOW);
    expect(running).toEqual({ since: 40_000, line: "" });
    const done = followedTurn(running, { state: state(false), messages: [said("\nAll green\nmore")] }, NOW);
    expect(done).toEqual({ since: 40_000, until: NOW, line: "All green" });
    expect(followedTurn(done, { state: state(false), messages: [] }, NOW + 5)).toEqual(done);
  });

  it("starts a new turn after a finished one and keeps the time of a running one", () => {
    const done = { since: 1, until: 2, line: "Done" };
    const again = followedTurn(done, { state: state(true), messages: [] }, NOW);
    expect(again).toEqual({ since: NOW, line: "Done" });
    expect(followedTurn(again, { state: state(true), messages: [] }, NOW + 5).since).toBe(NOW);
  });

  it("reads the last finished answer, not the one being written", () => {
    expect(answerLine([said("First"), said("Second", true)])).toBe("First");
    expect(answerLine([])).toBeUndefined();
  });

  it("drops the line of an answer a rewind erased", () => {
    const turn = { since: 1, until: 2, line: "Second" };
    const messages = [said("First"), said("Second")];
    expect(cutTurn(turn, { from: 0, messages }, 1)).toEqual({ ...turn, line: "First" });
    expect(cutTurn(turn, { from: 0, messages }, 0).line).toBe("");
    expect(cutTurn(turn, { from: 4, messages: [said("Second")] }, 4).line).toBe("");
    expect(cutTurn(turn, { from: 4, messages: [] }, 2).line).toBe("");
  });

  it("keeps the line of an earlier answer that is not loaded", () => {
    const turn = { line: "Earlier" };
    expect(cutTurn(turn, { from: 4, messages: [said("Half", true)] }, 4).line).toBe("Earlier");
  });

  it("trusts the snapshot over the line it knew", () => {
    const chat = { chat: { environment: "main", terminal: 1 }, from: 0, asks: [], attached: [], state: state(false) };
    const known = { "main/1": { since: 1, until: 2, line: "Erased" } };
    const line = (messages: ChatMessage[]) => resumedTurns({ "main/1": { ...chat, messages } }, known, NOW)["main/1"]?.line;
    expect(line([])).toBe("");
    expect(line([said("Kept")])).toBe("Kept");
  });

  it("claims no duration for a turn that ended while disconnected", () => {
    const chat = { chat: { environment: "main", terminal: 1 }, from: 0, asks: [], attached: [], messages: [] };
    const known = { "main/1": { since: 5, line: "x" }, "main/2": { since: 1, until: 9, line: "y" } };
    expect(resumedTurns({ "main/1": { ...chat, state: state(false) } }, known, NOW)).toEqual({
      "main/1": { line: "" },
      "main/2": { since: 1, until: 9, line: "y" },
    });
  });
});
