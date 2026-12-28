import { describe, expect, it } from "vitest";
import type { TerminalNode } from "../../protocol/TerminalNode";
import { noticeDot, sessionCaption, sessionIcon, sessionNotice, sessionTooltip, statusLook } from "./sessionDetail";

function node(id: number, harness: TerminalNode["harness"]): TerminalNode {
  return { id, title: `tab ${id}`, state: "Idle", text_scale: 1, kind: "Chat", harness };
}

describe("a session row", () => {
  it("captions the first agent harness and the tab count like the desktop", () => {
    expect(sessionCaption([node(1, "Shell"), node(2, "ClaudeCode")], undefined)).toBe("Claude Code · 2 tabs");
    expect(sessionCaption([node(1, "Shell")], undefined)).toBe("1 tabs");
  });

  it("draws the session's own icon, layers by default", () => {
    expect(sessionIcon(undefined)).toBe("layers-01");
    expect(sessionIcon("branch")).toBe("git-branch");
  });

  it("shows a status only for working, waiting and done sessions", () => {
    expect(statusLook("Idle")).toBeUndefined();
    expect(statusLook("Working")?.spins).toBe(true);
    expect(statusLook("WaitingForInput")?.tone).toBe("attention");
  });

  it("dots a session with its raised notice, or with what its agents wait on", () => {
    expect(noticeDot(sessionNotice("Idle", "error"))).toEqual({ tone: "failed", label: "Failed" });
    expect(noticeDot(sessionNotice("WaitingForInput", undefined))?.tone).toBe("waiting");
    expect(noticeDot(sessionNotice("Done", undefined))?.tone).toBe("unread");
    expect(noticeDot(sessionNotice("Working", undefined))).toBeUndefined();
  });

  it("says in the tooltip what the desktop's plain row leaves out", () => {
    expect(sessionTooltip("Fix login", "Codex · 2 tabs", "Working", undefined)).toBe("Fix login · Codex · 2 tabs · Working");
    expect(sessionTooltip("Fix login", "1 tabs", "Idle", undefined)).toBe("Fix login · 1 tabs");
  });
});
