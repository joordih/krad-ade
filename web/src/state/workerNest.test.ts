import { describe, expect, it } from "vitest";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { Session } from "../protocol/Session";
import type { Worker } from "../protocol/Worker";
import { groupsOf } from "./sessions";
import { LOCAL } from "./runtimes";
import { EMPTY_VIEW } from "./runtimeView";
import type { AppState } from "./store";
import { sessionLedBy, workerItems } from "./workers";

const PROJECT = 1;
const WORKTREE = 2;
const FIRST = 10;
const SECOND = 11;

function session(id: number, group: number, workers: Worker[] = []): Session {
  const lead = workers.length > 0 ? { preset: "Codex", model: null, terminal: FIRST, workers } : null;
  return { id, group, name: `s${id}`, tabs: { tabs: [] }, lead } as unknown as Session;
}

function environment(sessions: Session[]): EnvironmentData {
  return {
    name: "main",
    nodes: [],
    groups: [
      { id: PROJECT, name: "krad", root: "/krad" },
      { id: WORKTREE, name: "fix", root: "/krad.worktrees/fix", worktree: { repo_root: "/krad", branch: "fix" } },
    ],
    sessions,
  } as unknown as EnvironmentData;
}

function projects(data: EnvironmentData) {
  const state = { views: { [LOCAL]: { ...EMPTY_VIEW, environments: [data] } } } as unknown as AppState;
  return groupsOf(state, "main").map(({ group, sessions }) => [group?.id, sessions.map((item) => item.session.id)]);
}

describe("subagents that work in their own worktree", () => {
  const open: Worker = { terminal: 20, task: "Fix", session: 6 };

  it("are listed in their lead's project", () => {
    expect(projects(environment([session(5, PROJECT, [open]), session(6, WORKTREE)]))).toEqual([[PROJECT, [5, 6]]]);
  });

  it("leave no project behind when they close", () => {
    const closed: Worker = { ...open, session: null, reopen: { harness: "Codex", group: WORKTREE, resume: "r" } };
    expect(projects(environment([session(5, PROJECT, [closed])]))).toEqual([[PROJECT, [5]]]);
  });

  it("share the worktree with a session of the user, which stays a project", () => {
    const data = environment([session(5, PROJECT, [open]), session(6, WORKTREE), session(7, WORKTREE)]);
    expect(projects(data)).toEqual([[PROJECT, [5, 6]], [WORKTREE, [7]]]);
  });

  it("belong to the chat that asked for them", () => {
    const data = environment([session(5, PROJECT, [open, { terminal: 21, task: "Other", session: null, led_by: SECOND }])]);
    const lead = sessionLedBy(data, SECOND);
    expect(lead?.id).toBe(5);
    const of = (chat: number) => workerItems(data, lead, [], undefined, chat).map((item) => item.terminal);
    expect([of(FIRST), of(SECOND)]).toEqual([[20], [21]]);
  });
});
