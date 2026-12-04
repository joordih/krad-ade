import { describe, expect, it } from "vitest";
import type { ChatEntry } from "../../../protocol/ChatEntry";
import type { TerminalGroup } from "../../../protocol/TerminalGroup";
import type { TerminalNode } from "../../../protocol/TerminalNode";
import { chatEntryText, historyCandidates, historyHits } from "./historySearch";

function node(id: number, extra: Partial<TerminalNode> = {}): TerminalNode {
  return { id, title: `chat ${id}`, state: "Idle", text_scale: 1, kind: "Chat", ...extra };
}

const groups: TerminalGroup[] = [{ id: 1, name: "main", root: "/repo" }];

describe("history search", () => {
  it("lists other readable chat nodes in the session", () => {
    expect(
      historyCandidates(
        [
          node(1, { harness: "ClaudeCode", resume: "r-1", group: 1 }),
          node(2, { harness: "ClaudeCode", resume: "r-2", group: 1 }),
          node(3, { harness: "ClaudeCode", group: 1 }),
          node(4, { kind: "Terminal", harness: "ClaudeCode", resume: "r-4", group: 1 }),
        ],
        groups,
        2,
      ),
    ).toEqual([{ terminal: 1, title: "chat 1", harness: "ClaudeCode", resume: "r-1", root: "/repo" }]);
  });

  it("extracts readable text from stored entries", () => {
    expect(chatEntryText({ User: { text: "asked", preset: "ClaudeCode", model: null } })).toBe("asked");
    expect(chatEntryText({ Event: { Text: "said" } })).toBe("said");
    expect(chatEntryText({ Event: { Thinking: "thought" } })).toBe("thought");
    expect(chatEntryText({ Event: { Checklist: { items: [{ text: "step", status: "done" }] } } })).toBe("step");
    expect(chatEntryText({ Event: "Done" })).toBe("");
  });

  it("finds hits across chats, capped at the limit", () => {
    const candidate = { terminal: 1, title: "chat 1", harness: "ClaudeCode" as const, resume: "r-1", root: "/repo" };
    const entries: ChatEntry[] = [
      { User: { text: "a needle here", preset: "ClaudeCode", model: null } },
      { Event: { Thinking: "another needle" } },
    ];
    const hits = historyHits([{ candidate, entries }], "needle");
    expect(hits).toHaveLength(2);
    expect(hits[0]?.candidate).toEqual(candidate);
    expect(historyHits([{ candidate, entries }], "needle", 1)).toHaveLength(1);
    expect(historyHits([{ candidate, entries }], "")).toEqual([]);
  });
});
