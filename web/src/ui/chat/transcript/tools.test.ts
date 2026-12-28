import { describe, expect, it } from "vitest";
import type { AnswerPart } from "../../../protocol/AnswerPart";
import type { ChatMessage } from "../../../protocol/ChatMessage";
import type { ToolCall } from "../../../protocol/ToolCall";
import { activityLabel, blocksOf, groupSummary, oneLine, toolTarget, toolVerb, verdictLabel } from "./tools";

function call(kind: ToolCall["kind"], name: string = kind, summary = ""): ToolCall {
  return { name, kind, summary };
}

function message(speaker: ChatMessage["speaker"], parts: AnswerPart[] = []): ChatMessage {
  return { speaker, text: "", parts, error: null, running: true, mentions: [], checklist: null, rewind: null, tool_outputs: {} };
}

describe("tool groups", () => {
  it("folds consecutive tool calls into one group between other parts", () => {
    const blocks = blocksOf([{ text: "a" }, { tool: call("Shell") }, { tool: call("Read") }, { text: "b" }, { tool: call("Edit") }]);
    expect(blocks.map((block) => (block.kind === "tools" ? block.calls.length : "part"))).toEqual(["part", 2, "part", 1]);
  });

  it("leaves out a plain permission of a tool, and keeps every other answer", () => {
    const allowed: AnswerPart = { ask: { subject: "Bash: ls", verdict: "Allowed" } };
    const denied: AnswerPart = { ask: { subject: "Bash: rm", verdict: "Denied" } };
    const kinds = (parts: AnswerPart[]) => blocksOf(parts).map((block) => (block.kind === "tools" ? block.calls.length : "part"));
    expect(kinds([{ tool: call("Shell") }, allowed, { tool: call("Shell") }])).toEqual([2]);
    expect(kinds([{ tool: call("Shell") }, denied, { tool: call("Shell") }])).toEqual([1, "part", 1]);
    expect(kinds([allowed])).toEqual(["part"]);
  });

  it("sums a group like the desktop", () => {
    expect(groupSummary([call("Shell", "Bash")])).toBe("Bash");
    expect(groupSummary([call("Other", "mcp__krad_code__agent_spawn")])).toBe("Start subagent");
    expect(groupSummary([call("Shell"), call("Fetch")])).toBe("Ran 2 tools");
    expect(groupSummary([call("Read"), call("Search"), call("Edit")])).toBe("Explored 2 files, edited 1");
    expect(groupSummary([call("Edit"), call("Shell")])).toBe("Edited 1 file, ran 1 tool");
  });

  it("names each row by its kind and points it at its summary, or at the file it edits", () => {
    expect(toolVerb(call("Shell"))).toBe("Run");
    expect(toolVerb(call("Other", "mcp__docs"))).toBe("mcp__docs");
    expect(toolVerb(call("Other", "mcp__krad_code__agent_wait"))).toBe("Check subagent");
    expect(toolTarget(call("Shell", "Bash", "cargo test\n--all"))).toBe("cargo test…");
    expect(toolTarget({ ...call("Edit"), edits: [{ path: "/r/a.rs", lines: [] }] })).toBe("/r/a.rs");
    expect(oneLine("  ls  ")).toBe("ls");
  });

  it("tells what the agent does now from its last tool", () => {
    const running = [{ tool: call("Shell", "Bash", "cargo test") }, { thinking: "hm" }] satisfies AnswerPart[];
    expect(activityLabel([message("assistant", running)])).toBe("Run cargo test");
    expect(activityLabel([message("assistant", [{ tool: call("Read") }])])).toBe("Read…");
    expect(activityLabel([message("assistant", [{ tool: call("Read") }, { text: "Done" }])])).toBe("Working…");
    expect(activityLabel([message("user")])).toBe("Working…");
    expect(activityLabel([])).toBe("Working…");
  });

  it("words how an ask ended", () => {
    expect(verdictLabel("AllowedAlways")).toBe("Always allowed");
    expect(verdictLabel({ PlanApproved: "manual" })).toBe("Plan approved");
  });
});
