import { afterEach, describe, expect, it, vi } from "vitest";
import type { EnvironmentData } from "../../protocol/EnvironmentData";
import type { Session } from "../../protocol/Session";
import type { Worker } from "../../protocol/Worker";
import { dialogs } from "../../state/dialogs";
import type { AppStore } from "../../state/store";
import { workerItem } from "../../state/workers";
import { WORKTREE_CHANGED } from "../../state/workerWorktrees";
import { workerActions } from "./workerActions";

const worker: Worker = { terminal: 7, task: "Fix", session: null, reopen: { harness: "ClaudeCode", group: 5, resume: "r" } };
const lead = { id: 1, group: 4, lead: { workers: [worker] } } as unknown as Session;
const before = {
  name: "main",
  nodes: [],
  groups: [{ id: 5, name: "fix", root: "/fix", worktree: { repo_root: "/repo", branch: "b" } }],
  sessions: [lead],
} as unknown as EnvironmentData;

function setup() {
  const live = { environments: [before] };
  const send = vi.fn(async () => ({ outcome: "accepted" }));
  const notify = vi.fn();
  const store = { view: () => live, send, notify } as unknown as AppStore;
  const actions = workerActions({ store, runtime: "local", environment: before, lead, settings: undefined });
  return { live, send, notify, remove: () => actions.removeWorktree(workerItem(before, worker, [])) };
}

describe("removing a worker's worktree", () => {
  afterEach(() => {
    while (dialogs.snapshot().current) dialogs.cancel();
  });

  it("removes it once confirmed", async () => {
    const { send, remove } = setup();
    const removing = remove();
    dialogs.answer(true);
    await removing;
    expect(send).toHaveBeenCalledExactlyOnceWith(
      "local",
      expect.objectContaining({ environment: "main", group: 5, act: { verb: "remove_worktree" } }),
    );
  });

  it("keeps it when a session starts using it while the user confirms", async () => {
    const { live, send, notify, remove } = setup();
    const removing = remove();
    const other = { id: 2, group: 5 } as unknown as Session;
    live.environments = [{ ...before, sessions: [lead, other] }];
    dialogs.answer(true);
    await removing;
    expect(send).not.toHaveBeenCalled();
    expect(notify).toHaveBeenCalledWith(WORKTREE_CHANGED);
  });

  it("does nothing when the user cancels", async () => {
    const { send, notify, remove } = setup();
    const removing = remove();
    dialogs.cancel();
    await removing;
    expect(send).not.toHaveBeenCalled();
    expect(notify).not.toHaveBeenCalled();
  });
});
