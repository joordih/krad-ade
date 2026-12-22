import { describe, expect, it } from "vitest";
import type { ChatMessage } from "../protocol/ChatMessage";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { PendingAsk } from "../protocol/PendingAsk";
import type { Session } from "../protocol/Session";
import type { TerminalNode } from "../protocol/TerminalNode";
import type { Worker } from "../protocol/Worker";
import { chatKey, type ChatView } from "./chats";
import {
  CLOSED_LABEL,
  STARTING_LABEL,
  STOP_WARNING,
  askChoices,
  askPhrase,
  delegationState,
  formatTokens,
  formatUsd,
  hasWorkingWorkers,
  latestActivity,
  leadEnding,
  shownActivity,
  spendCaption,
  workerCardSpots,
  workerItem,
  workerState,
  workerWorktree,
  workersOf,
} from "./workers";

const TASK = "Fix the refunds";
const WORKER_TERMINAL = 7;
const LEAD_TERMINAL = 2;
const SESSION_ID = 3;
const GROUP_ID = 4;

function worker(overrides: Partial<Worker> = {}): Worker {
  return {
    terminal: WORKER_TERMINAL,
    task: TASK,
    session: SESSION_ID,
    reopen: { harness: "ClaudeCode", group: GROUP_ID, resume: "resume-1" },
    ...overrides,
  };
}

function node(id: number, state: TerminalNode["state"]): TerminalNode {
  return { id, title: `tab ${id}`, state, text_scale: 1, kind: "Chat" };
}

function session(workers: Worker[]): Session {
  return {
    id: SESSION_ID,
    group: GROUP_ID,
    name: "Refunds",
    tabs: { tabs: [], active: 0, next_tab: 1 },
    panes: { panes: [], root: { pane: 0 }, next_id: 1 },
    lead: { preset: "ClaudeCode", model: null, workers, terminal: LEAD_TERMINAL },
  };
}

function environment(workers: Worker[], nodes: TerminalNode[] = []): EnvironmentData {
  return {
    name: "main",
    nodes,
    meta: {},
    next_id: 10,
    groups: [{ id: GROUP_ID, name: "refunds", root: "/repo", branch: "refunds" }],
    sessions: [session(workers)],
  } as unknown as EnvironmentData;
}

function message(parts: ChatMessage["parts"], outputs: ChatMessage["tool_outputs"] = {}): ChatMessage {
  return {
    speaker: "assistant",
    text: "",
    parts,
    error: null,
    running: false,
    mentions: [],
    checklist: null,
    rewind: null,
    tool_outputs: outputs,
  };
}

function ask(overrides: Partial<PendingAsk> = {}): PendingAsk {
  return {
    ask: 9,
    agent: { environment: "main", terminal: WORKER_TERMINAL },
    request: { tool: "Bash", input: {}, suggestions: [] },
    kind: { permission: { tool: "Bash", kind: "Shell", summary: "bun test", title: null, edit: null } },
    can_allow_always: true,
    ...overrides,
  };
}

describe("workers of a lead", () => {
  it("lists the workers of its session's lead", () => {
    const lead = session([worker()]);
    expect(workersOf(lead).map((known) => known.terminal)).toEqual([WORKER_TERMINAL]);
    expect(workersOf(undefined)).toEqual([]);
  });

  it("shows a closed worker with its reopen state", () => {
    const item = workerItem(environment([worker({ session: null })]), worker({ session: null }), []);
    expect(item.open).toBe(false);
    expect(item.activity).toBe(CLOSED_LABEL);
    expect(item.reopenable).toBe(true);
    expect(item.state).toBeUndefined();
  });

  it("shows an open worker's state and makes a pending ask wait for input", () => {
    const open = environment([worker()], [node(WORKER_TERMINAL, "Working")]);
    const idle = workerItem(open, worker(), []);
    expect(idle.open).toBe(true);
    expect(idle.state).toBe("Working");
    expect(idle.activity).toBe("");
    const waiting = workerItem(open, worker(), [ask()]);
    expect(waiting.needsYou).toBe(true);
    expect(workerState(waiting)).toBe("WaitingForInput");
  });

  it("finds the group worktree of a worker", () => {
    const found = workerWorktree(environment([worker()]), worker());
    expect(found?.root).toBe("/repo");
  });

  it("knows whether workers are still working", () => {
    const working = environment([worker()], [node(WORKER_TERMINAL, "Working")]);
    const idle = environment([worker()], [node(WORKER_TERMINAL, "Idle")]);
    expect(hasWorkingWorkers(working, working.sessions?.[0])).toBe(true);
    expect(hasWorkingWorkers(idle, idle.sessions?.[0])).toBe(false);
  });
});

describe("worker activity and spend", () => {
  it("takes the latest text line or tool row", () => {
    expect(latestActivity([message([{ text: "first\n  last line  " }])])).toBe("last line");
    expect(
      latestActivity([
        message([{ text: "hello" }]),
        message([{ tool: { name: "Bash", kind: "Shell", summary: "bun test" } }]),
      ]),
    ).toBe("Bash bun test");
  });

  it("shows the starting label until the chat answers", () => {
    const chat = { chat: { environment: "main", terminal: WORKER_TERMINAL }, state: undefined, from: 0, messages: [], asks: [], attached: [] } as unknown as ChatView;
    expect(shownActivity(chat)).toBe("");
    const starting = { ...chat, state: { launch: "starting" } } as unknown as ChatView;
    expect(shownActivity(starting)).toBe(STARTING_LABEL);
  });

  it("formats spend for the card caption", () => {
    expect(formatUsd(0)).toBe("$0.00");
    expect(formatUsd(0.004)).toBe("<$0.01");
    expect(formatUsd(1.234)).toBe("$1.23");
    expect(formatTokens(999)).toBe("999");
    expect(formatTokens(1200)).toBe("1.2k");
    expect(formatTokens(2_500_000)).toBe("2.5M");
    const spend = { tokens: { input: 1000, output: 200, cache_read: 0, cache_write: 0 }, cost: 0.5 };
    expect(spendCaption(spend)).toBe("$0.50 · 1.2k tokens");
    expect(spendCaption(undefined)).toBeNull();
  });
});

describe("a lead ending", () => {
  it("warns only when a worker is still working", () => {
    const working = environment([worker()], [node(WORKER_TERMINAL, "Working")]);
    const ending = leadEnding(working, working.sessions?.[0], "dismiss");
    expect(ending.working).toBe(true);
    expect(ending.warning).toBe(STOP_WARNING);
    const idle = environment([worker()], [node(WORKER_TERMINAL, "Idle")]);
    expect(leadEnding(idle, idle.sessions?.[0], "dismiss").warning).toBeNull();
  });
});

describe("spawn rows in a lead's transcript", () => {
  const cards = [workerItem(environment([worker()], [node(WORKER_TERMINAL, "Working")]), worker(), [])];

  it("replaces the shell command that spawned a worker", () => {
    const call = { id: "tool-1", name: "Bash", kind: "Shell" as const, summary: `krad-ade-agents spawn ${TASK}` };
    const spots = workerCardSpots(message([{ tool: call }]), cards);
    expect(spots.map((spot) => spot.item.terminal)).toEqual([WORKER_TERMINAL]);
  });

  it("keeps the latest successful spawn and ignores failed ones", () => {
    const first = { id: "tool-1", name: "Bash", kind: "Shell" as const, summary: `krad-ade-agents spawn ${TASK}` };
    const second = { id: "tool-2", name: "Bash", kind: "Shell" as const, summary: `krad-ade-agents spawn ${TASK}` };
    const spots = workerCardSpots(message([{ tool: first }, { tool: second }]), cards);
    expect(spots).toHaveLength(1);
    expect(spots[0]?.call.id).toBe("tool-2");
    const failed = workerCardSpots(message([{ tool: second }], { "tool-2": { text: "no", failure: "failed" } }), cards);
    expect(failed).toEqual([]);
  });

  it("does not replace other shell commands", () => {
    const call = { id: "tool-1", name: "Bash", kind: "Shell" as const, summary: "bun test" };
    expect(workerCardSpots(message([{ tool: call }]), cards)).toEqual([]);
  });
});

describe("link requests", () => {
  it("names the link request without its url and offers to decline it", () => {
    const urlAsk = ask({
      kind: {
        url: {
          agent: "Claude Code",
          message: "Authorize access",
          url: "https://login.example.test/connect?token=secret-token",
          host: "login.example.test",
        },
      },
    });
    expect(askPhrase(urlAsk)).toBe("Claude Code wants to open a link");
    expect(askPhrase(urlAsk)).not.toContain("secret-token");
    expect(askChoices(urlAsk)).toEqual([
      { label: "Deny", answer: { deny: { message: "Denied from the workers view." } }, rejecting: true },
    ]);
  });
});

describe("delegation permissions", () => {
  it("only answers with the answer permission", () => {
    expect(delegationState([ask()], ["read", "answer"])).toEqual({ canAnswer: true, pending: 1 });
    expect(delegationState([], ["read", "drive"]).canAnswer).toBe(false);
  });
});

describe("worker transcript keys", () => {
  it("uses the worker's own chat for activity", () => {
    const open = environment([worker()], [node(WORKER_TERMINAL, "Working")]);
    const chat = { chat: { environment: "main", terminal: WORKER_TERMINAL }, state: undefined, from: 0, messages: [message([{ text: "reading" }])], asks: [], attached: [] };
    const chats = { [chatKey({ environment: "main", terminal: WORKER_TERMINAL })]: chat };
    const item = workerItem(open, worker(), []);
    expect(shownActivity(chats[chatKey({ environment: "main", terminal: WORKER_TERMINAL })] as ChatView)).toBe("reading");
    expect(item.terminal).toBe(WORKER_TERMINAL);
  });
});
