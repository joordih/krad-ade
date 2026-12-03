import { describe, expect, it } from "vitest";
import type { ChatMessage } from "../../../protocol/ChatMessage";
import { activeHit, searchTranscript, snippetAround, stepHit } from "./search";

function message(text: string): ChatMessage {
  return {
    speaker: "assistant",
    text,
    parts: [],
    error: null,
    running: false,
    mentions: [],
    checklist: null,
    rewind: null,
    tool_outputs: {},
  };
}

describe("transcript search", () => {
  it("finds every occurrence, ignoring case", () => {
    const hits = searchTranscript([message("Plan the plan"), message("nothing")], "PLAN");
    expect(hits).toHaveLength(2);
    expect(hits[0]).toMatchObject({ index: 0, at: 0 });
    expect(hits[1]).toMatchObject({ index: 0, at: 9 });
  });

  it("ignores an empty query", () => {
    expect(searchTranscript([message("anything")], "   ")).toEqual([]);
  });

  it("walks hits in both directions and wraps", () => {
    expect(stepHit(3, 0, true)).toBe(1);
    expect(stepHit(3, 2, true)).toBe(0);
    expect(stepHit(3, 0, false)).toBe(2);
    expect(stepHit(0, 0, true)).toBe(0);
  });

  it("clamps the active hit", () => {
    const hits = searchTranscript([message("a hit")], "hit");
    expect(activeHit(hits, 99)?.index).toBe(0);
    expect(activeHit([], 0)).toBeUndefined();
  });

  it("cuts a short snippet around the match", () => {
    const text = `${"before ".repeat(12)}needle${" after".repeat(12)}`;
    const snippet = snippetAround(text, text.indexOf("needle"));
    expect(snippet.startsWith("…")).toBe(true);
    expect(snippet.endsWith("…")).toBe(true);
    expect(snippet).toContain("needle");
  });
});
