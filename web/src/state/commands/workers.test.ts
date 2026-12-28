import { describe, expect, it } from "vitest";
import type { PendingAsk } from "../../protocol/PendingAsk";
import type { TerminalNode } from "../../protocol/TerminalNode";
import type { Worker } from "../../protocol/Worker";
import {
  DELEGATION_REFUSED,
  answerWorkerAskCommand,
  closeWorkerCommand,
  decideWorkerAskCommand,
  refuseDelegationCommand,
  removeWorkerWorktreeCommand,
  reopenWorkerCommands,
  reopenWorkerNode,
  respondDelegationCommand,
  spawnWorkerCommand,
  stopWorkerCommands,
  workerMode,
} from "./workers";

const worker: Worker = {
  terminal: 7,
  task: "Fix refunds",
  session: 3,
  reopen: { harness: "ClaudeCode", group: 4, resume: "resume-1" },
};

const ask: PendingAsk = {
  ask: 9,
  agent: { environment: "main", terminal: 7 },
  request: { tool: "Bash", input: {}, suggestions: [] },
  kind: { permission: { tool: "Bash", kind: "Shell", summary: "bun test", title: null, edit: null } },
  can_allow_always: true,
};

describe("agent worker commands", () => {
  it("starts a worker from its lead", () => {
    expect(spawnWorkerCommand("main", 2, "ClaudeCode", "  Fix refunds ")).toEqual({
      area: "agent",
      environment: "main",
      lead: 2,
      act: { verb: "start_worker", agent: "ClaudeCode", worktree: null, task: "Fix refunds" },
    });
    expect(spawnWorkerCommand("main", 2, "ClaudeCode", "   ")).toBeUndefined();
  });

  it("closes a worker with explicit fate", () => {
    expect(closeWorkerCommand("main", 2, 7, "cancel_turn", "remove")).toEqual({
      area: "agent",
      environment: "main",
      lead: 2,
      act: { verb: "close_worker", worker: 7, when_working: "cancel_turn", worktree: "remove" },
    });
    expect(closeWorkerCommand("main", 2, 7)).toMatchObject({ act: { when_working: "refuse", worktree: "keep" } });
  });
});

describe("stopping a lead's workers", () => {
  it("stops each open worker by its kind and leaves closed ones alone", () => {
    const nodes: TerminalNode[] = [
      { id: 7, title: "chat", state: "Idle", text_scale: 1, kind: "Chat" },
      { id: 8, title: "shell", state: "Idle", text_scale: 1 },
      { id: 9, title: "closed", state: "Idle", text_scale: 1, kind: "Chat" },
    ];
    const workers = [worker, { ...worker, terminal: 8 }, { ...worker, terminal: 9, session: null }];
    expect(stopWorkerCommands({ name: "main", nodes }, workers)).toMatchObject([
      { area: "chat", verb: "close", chat: { terminal: 7 } },
      { area: "node", edit: { verb: "close", terminal: 7 } },
      { area: "terminal", verb: "close", terminal: { terminal: 8 } },
      { area: "node", edit: { verb: "close", terminal: 8 } },
    ]);
  });
});

describe("reopening a closed worker", () => {
  it("builds the worker node from its reopen state", () => {
    expect(reopenWorkerNode(worker, "Claude Code")).toEqual({
      id: 7,
      title: "Claude Code · 7",
      state: "Idle",
      harness: "ClaudeCode",
      resume: "resume-1",
      group: 4,
      text_scale: 1,
      kind: "Chat",
    });
    expect(reopenWorkerNode({ ...worker, reopen: null }, "Claude Code")).toBeUndefined();
  });

  it("opens the node as a worker, resumes it and opens its chat", () => {
    const commands = reopenWorkerCommands("main", 2, 5, worker, "Claude Code", () => "resume-2");
    expect(commands[0]).toMatchObject({
      area: "node",
      edit: {
        verb: "open",
        place: { at: "worker", session: 5, spawn: { lead: 2, task: "Fix refunds" }, cloud: null },
      },
    });
    expect(commands[1]).toEqual({ area: "node", environment: "main", edit: { verb: "resume_worker", terminal: 7, resume: "resume-1" } });
    expect(commands[2]).toMatchObject({ area: "chat", verb: "open", chat: { environment: "main", terminal: 7 } });
  });
});

describe("the choice of a reopened worker", () => {
  const choice = { model: "opus", effort: "high", mode: "plan" } as const;
  const chosen: Worker = { ...worker, reopen: { harness: "ClaudeCode", group: 4, resume: "resume-1", choice } };

  it("goes on with its model, effort and permissions", () => {
    const [open, , chat] = reopenWorkerCommands("main", 2, 5, chosen, "Claude Code", () => "resume-2", "auto");
    expect(open).toMatchObject({ edit: { node: { choice } } });
    expect(chat).toMatchObject({ start: { model: "opus", effort: "high", permission_mode: "plan" } });
  });

  it("takes the permissions of its lead when it chose none", () => {
    const [, , chat] = reopenWorkerCommands("main", 2, 5, worker, "Claude Code", () => "resume-2", "auto");
    expect(chat).toMatchObject({ start: { model: null, effort: null, permission_mode: "auto" } });
  });

  it("adapts the lead's permissions to its harness as the runtime does", () => {
    expect(workerMode("plan", "Codex")).toBe("plan");
    expect(workerMode("dontAsk", "Codex")).toBe("auto");
    expect(workerMode("bypassPermissions", "Codex")).toBe("bypassPermissions");
    expect(workerMode("bypassPermissions", "Opencode")).toBe("auto");
    expect(workerMode("auto", "Acp:gemini")).toBeNull();
    expect(workerMode(undefined, "ClaudeCode")).toBeNull();
  });
});

describe("bus commands", () => {
  it("answers a worker ask on the bus", () => {
    expect(answerWorkerAskCommand(ask, "allow")).toEqual({ area: "bus", verb: "answer", ask: 9, answer: "allow" });
    expect(decideWorkerAskCommand(ask, "Pass")).toEqual({ area: "bus", verb: "answer_ask", ask: 9, decision: "Pass" });
  });

  it("removes a worker's worktree through git", () => {
    expect(removeWorkerWorktreeCommand("main", 4)).toEqual({
      area: "git",
      environment: "main",
      group: 4,
      act: { verb: "remove_worktree" },
    });
  });

  it("answers and refuses a delegated request", () => {
    expect(respondDelegationCommand(11, { Spawned: { terminal: 7 } })).toEqual({
      area: "bus",
      verb: "respond",
      delegation: 11,
      response: { Spawned: { terminal: 7 } },
    });
    expect(refuseDelegationCommand(11)).toMatchObject({
      response: { Error: { code: "unsupported", message: DELEGATION_REFUSED } },
    });
  });
});
