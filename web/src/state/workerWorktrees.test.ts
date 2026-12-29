import { describe, expect, it } from "vitest";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { Session } from "../protocol/Session";
import type { Worker } from "../protocol/Worker";
import { removableWorktree } from "./workerWorktrees";

const LEAD = 1;
const LEAD_GROUP = 4;
const WORKTREE = 5;
const TERMINAL = 7;

function closed(terminal: number, group: number): Worker {
  return { terminal, task: "Fix", session: null, reopen: { harness: "ClaudeCode", group, resume: `resume-${terminal}` } };
}

function session(id: number, group: number, workers: Worker[] = []): Session {
  return { id, group, lead: { preset: "ClaudeCode", model: null, workers } } as unknown as Session;
}

function environment(workers: Worker[], extra: Partial<EnvironmentData> = {}, others: Session[] = []): EnvironmentData {
  const worktree = { repo_root: "/repo", branch: "b" };
  return {
    name: "main",
    nodes: [],
    groups: [
      { id: LEAD_GROUP, name: "lead", root: "/lead", worktree },
      { id: WORKTREE, name: "fix", root: "/fix", worktree },
      { id: 6, name: "plain", root: "/plain" },
    ],
    sessions: [session(LEAD, LEAD_GROUP, workers), ...others],
    ...extra,
  } as unknown as EnvironmentData;
}

function removable(data: EnvironmentData): number | undefined {
  return removableWorktree(data, LEAD, TERMINAL)?.id;
}

describe("the worktree a closed worker leaves", () => {
  const own = closed(TERMINAL, WORKTREE);

  it("is removable when only that worker used it", () => {
    expect(removable(environment([own]))).toBe(WORKTREE);
  });

  it("is never the lead's own worktree nor a plain folder", () => {
    expect(removable(environment([closed(TERMINAL, LEAD_GROUP)]))).toBeUndefined();
    expect(removable(environment([closed(TERMINAL, 6)]))).toBeUndefined();
  });

  it("belongs to the lead that owns the worker", () => {
    const data = environment([], {}, [session(2, LEAD_GROUP, [own])]);
    expect(removable(data)).toBeUndefined();
    expect(removableWorktree(data, 2, TERMINAL)?.id).toBe(WORKTREE);
  });

  it("stays while the worker is open", () => {
    expect(removable(environment([{ ...own, session: 3 }]))).toBeUndefined();
  });

  it("stays while a session, a terminal or another worker uses it", () => {
    expect(removable(environment([own], {}, [session(2, WORKTREE)]))).toBeUndefined();
    const node = { id: 9, group: WORKTREE } as EnvironmentData["nodes"][number];
    expect(removable(environment([own], { nodes: [node] }))).toBeUndefined();
    expect(removable(environment([own, closed(8, WORKTREE)]))).toBeUndefined();
    expect(removable(environment([own], {}, [session(2, LEAD_GROUP, [closed(8, WORKTREE)])]))).toBeUndefined();
  });

  it("stays while the archive keeps the work of others in it", () => {
    const archive = (resume: string) =>
      ({ sessions: [{ id: 1, group: WORKTREE, chats: [{ resume }] }] }) as unknown as EnvironmentData["archive"];
    expect(removable(environment([own], { archive: archive("other") }))).toBeUndefined();
    expect(removable(environment([own], { archive: archive("resume-7") }))).toBe(WORKTREE);
  });
});
