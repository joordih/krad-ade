import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import type { AgentState } from "../../protocol/AgentState";
import type { ChatState } from "../../protocol/ChatState";
import type { EnvironmentData } from "../../protocol/EnvironmentData";
import type { Session } from "../../protocol/Session";
import type { TerminalNode } from "../../protocol/TerminalNode";
import type { Worker } from "../../protocol/Worker";
import type { ChatView } from "../../state/chats";
import { EMPTY_VIEW } from "../../state/runtimeView";
import { NO_WATCH, watched } from "./subagentOffer";
import { subagentAge, subagentsOf, subagentsSummary, subagentTook } from "./subagents";
import { SubagentsList } from "./SubagentsList";

const LEAD = { environment: "main", terminal: 1 };
const NOW = 200_000;

function session(id: number, terminal: number, lead?: Session["lead"]): Session {
  return { id, group: null, name: "", lead, tabs: { tabs: [{ tiles: [{ id: terminal }] }] } } as unknown as Session;
}

function node(id: number, state: AgentState): TerminalNode {
  return { id, title: "", state, text_scale: 1, kind: "Chat", harness: "Codex", choice: { model: "gpt-x" } };
}

function chat(terminal: number, state: Partial<ChatState>): ChatView {
  const full = { harness: "ClaudeCode", working: false, alive: true, problem: null, chosen_model: "opus", ...state } as ChatState;
  return { chat: { environment: "main", terminal }, state: full, from: 0, messages: [], asks: [], attached: [] };
}

const workers: Worker[] = [
  { terminal: 2, task: "Old work\nwith details", session: null, reopen: { harness: "Codex", resume: "r" } },
  { terminal: 3, task: "Running work", session: 3 },
  { terminal: 4, task: "Broken work", session: 4 },
  { terminal: 5, task: "Asleep work", session: 5 },
];

const lead: Session["lead"] = {
  preset: "ClaudeCode",
  model: null,
  terminal: 1,
  workers,
  away: [{ environment: "mini", terminal: 3, task: "Away work", owes_report: true }],
};

const main = {
  name: "main",
  nodes: [node(3, "Working"), node(4, "Idle"), node(5, "Done")],
  groups: [],
  sessions: [session(1, 1, lead), session(3, 3), session(4, 4), session(5, 5)],
} as unknown as EnvironmentData;
const mini = { name: "mini", nodes: [node(3, "WaitingForInput")], groups: [], sessions: [session(8, 3)] } as unknown as EnvironmentData;

const view = {
  ...EMPTY_VIEW,
  environments: [main, mini],
  chats: { "main/3": chat(3, { working: true }), "main/4": chat(4, { problem: "No credit" }) },
  turns: {
    "main/2": { since: 10_000, until: 70_000, line: "All green" },
    "main/3": { since: 158_000, line: "" },
  },
};

describe("the subagents of a chat", () => {
  const agents = subagentsOf(view, LEAD);

  it("lists the active ones first, then the newest, with those on other machines", () => {
    expect(agents.map(({ title, kind, status }) => [title, kind, status])).toEqual([
      ["Away work", "waiting", "Waiting for input"],
      ["Running work", "running", "Running"],
      ["Asleep work", "done", "Done"],
      ["Broken work", "failed", "No credit"],
      ["Old work", "done", "Closed"],
    ]);
    expect(agents[0]).toMatchObject({ place: "mini", chat: { environment: "mini", terminal: 3 } });
    expect(subagentsSummary(agents)).toBe("1 running · 1 waiting · 2 done · 1 failed · 5 subagents");
  });

  it("names the harness and model of live, resting and closed ones", () => {
    expect(agents.map((agent) => agent.setup)).toEqual([
      "mini · Codex · gpt-x",
      "Claude Code · opus",
      "Codex · gpt-x",
      "Claude Code · opus",
      "Codex",
    ]);
  });

  it("tells time only when the runtime reported the turn", () => {
    expect(agents.map((agent) => subagentTook(agent, NOW))).toEqual([undefined, "42s", undefined, undefined, "1m"]);
    expect(agents.map((agent) => subagentAge(agent, NOW))).toEqual([undefined, undefined, undefined, undefined, "2m ago"]);
    expect(subagentAge({ until: NOW - 5000 }, NOW)).toBe("just now");
  });

  it("shows nothing for a chat that started none", () => {
    expect(subagentsOf(view, { environment: "main", terminal: 5 })).toEqual([]);
    expect(renderToStaticMarkup(<SubagentsList agents={[]} now={NOW} onOpen={vi.fn()} />)).toContain("No subagents yet");
  });

  it("keeps the result of a finished one in its row", () => {
    const html = renderToStaticMarkup(<SubagentsList agents={agents} now={NOW} onOpen={vi.fn()} />);
    expect(html).toContain("Codex · All green");
    expect(html).toContain("2m ago");
  });
});

describe("offering the panel", () => {
  it("offers it for a subagent started while the chat is watched, once", () => {
    const first = watched(NO_WATCH, "lead", ["a"]);
    expect(first.started).toBe(false);
    const next = watched(first.watch, "lead", ["a", "b"]);
    expect(next.started).toBe(true);
    expect(watched(next.watch, "lead", ["b"]).started).toBe(false);
    expect(watched(next.watch, "other", ["c"]).started).toBe(false);
  });
});
