import { describe, expect, it } from "vitest";
import type { Branch } from "../../protocol/Branch";
import type { FileChange } from "../../protocol/FileChange";
import {
  checkOutCommand,
  commitCommand,
  createBranchCommand,
  createTagCommand,
  createWorktreeCommand,
  deleteTagCommand,
  discardChangeCommand,
  discardFolderCommand,
  fetchCommand,
  gitCommand,
  openBranchWorktreeCommand,
  popStashCommand,
  pullCommand,
  pushCommand,
  pushTagsCommand,
  refreshGitCommand,
  removeWorktreeCommand,
  stageAllCommand,
  stageChangesCommand,
  stashCommand,
  syncCommand,
  unstageAllCommand,
  unstageChangesCommand,
} from "./git";

const change: FileChange = { path: "src/a.ts", kind: "modified", origin: null };

describe("git commands", () => {
  it("names the environment and the group on every request", () => {
    expect(gitCommand("main", 3, { verb: "refresh" })).toEqual({
      area: "git",
      environment: "main",
      group: 3,
      act: { verb: "refresh" },
    });
  });

  it("stages and unstages the given paths", () => {
    expect(stageChangesCommand("main", 3, ["a.ts", "b.ts"])).toEqual({
      area: "git",
      environment: "main",
      group: 3,
      act: { verb: "stage", paths: ["a.ts", "b.ts"] },
    });
    expect(unstageChangesCommand("main", 3, ["a.ts"])).toEqual({
      area: "git",
      environment: "main",
      group: 3,
      act: { verb: "unstage", paths: ["a.ts"] },
    });
  });

  it("stages and unstages everything", () => {
    expect(stageAllCommand("main", 3)).toMatchObject({ act: { verb: "stage_all" } });
    expect(unstageAllCommand("main", 3)).toMatchObject({ act: { verb: "unstage_all" } });
  });

  it("commits the message as typed and lets amend reuse the last one", () => {
    expect(commitCommand("main", 3, "  Fix it \n", "new", false)).toEqual({
      area: "git",
      environment: "main",
      group: 3,
      act: { verb: "commit", message: "  Fix it \n", mode: "new", push: false },
    });
    expect(commitCommand("main", 3, "Amend", "amend", true)).toMatchObject({
      act: { verb: "commit", message: "Amend", mode: "amend", push: true },
    });
    expect(commitCommand("main", 3, " \n ", "new", false)).toBeUndefined();
    expect(commitCommand("main", 3, "", "amend", false)).toMatchObject({
      act: { verb: "commit", message: "", mode: "amend", push: false },
    });
  });

  it("discards a file or a folder", () => {
    expect(discardChangeCommand("main", 3, change)).toEqual({
      area: "git",
      environment: "main",
      group: 3,
      act: { verb: "discard", change },
    });
    expect(discardFolderCommand("main", 3, "src")).toMatchObject({
      act: { verb: "discard_folder", folder: "src" },
    });
  });

  it("checks out the picked branch", () => {
    const branch: Branch = { name: "main", place: { place: "local" }, upstream: null, is_head: true };
    expect(checkOutCommand("main", 3, branch)).toEqual({
      area: "git",
      environment: "main",
      group: 3,
      act: { verb: "check_out", branch },
    });
  });

  it("creates and checks out branches and tags", () => {
    const branch = { name: "topic", place: { place: "local" as const }, upstream: null, is_head: false };
    expect(createBranchCommand("main", 3, "topic")).toMatchObject({ act: { verb: "create_branch", name: "topic" } });
    expect(createTagCommand("main", 3, "v1")).toMatchObject({ act: { verb: "create_tag", name: "v1" } });
    expect(deleteTagCommand("main", 3, "v1")).toMatchObject({ act: { verb: "delete_tag", name: "v1" } });
    expect(pushTagsCommand("main", 3)).toMatchObject({ act: { verb: "push_tags" } });
    expect(openBranchWorktreeCommand("main", 3, branch)).toMatchObject({
      act: { verb: "open_branch_worktree", branch },
    });
  });

  it("creates and removes worktrees", () => {
    expect(createWorktreeCommand("main", 3, "topic")).toMatchObject({ act: { verb: "create_worktree", name: "topic" } });
    expect(removeWorktreeCommand("main", 3)).toMatchObject({ act: { verb: "remove_worktree" } });
  });

  it("maps the toolbar actions", () => {
    expect(refreshGitCommand("main", 3)).toMatchObject({ act: { verb: "refresh" } });
    expect(fetchCommand("main", 3)).toMatchObject({ act: { verb: "fetch" } });
    expect(pullCommand("main", 3)).toMatchObject({ act: { verb: "pull" } });
    expect(pushCommand("main", 3)).toMatchObject({ act: { verb: "push" } });
    expect(syncCommand("main", 3)).toMatchObject({ act: { verb: "sync" } });
    expect(stashCommand("main", 3)).toMatchObject({ act: { verb: "stash" } });
    expect(popStashCommand("main", 3)).toMatchObject({ act: { verb: "pop_stash" } });
  });
});
