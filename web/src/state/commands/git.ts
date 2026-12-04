import type { Command } from "../../protocol/Command";
import type { Branch } from "../../protocol/Branch";
import type { CommitMode } from "../../protocol/CommitMode";
import type { FileChange } from "../../protocol/FileChange";
import type { GitAct } from "../../protocol/GitAct";
import type { GroupId } from "../../protocol/GroupId";

export function gitCommand(environment: string, group: GroupId, act: GitAct): Command {
  return { area: "git", environment, group, act };
}

export function refreshGitCommand(environment: string, group: GroupId): Command {
  return gitCommand(environment, group, { verb: "refresh" });
}

export function stageChangesCommand(environment: string, group: GroupId, paths: readonly string[]): Command {
  return gitCommand(environment, group, { verb: "stage", paths: [...paths] });
}

export function unstageChangesCommand(environment: string, group: GroupId, paths: readonly string[]): Command {
  return gitCommand(environment, group, { verb: "unstage", paths: [...paths] });
}

export function stageAllCommand(environment: string, group: GroupId): Command {
  return gitCommand(environment, group, { verb: "stage_all" });
}

export function unstageAllCommand(environment: string, group: GroupId): Command {
  return gitCommand(environment, group, { verb: "unstage_all" });
}

export function commitCommand(
  environment: string,
  group: GroupId,
  message: string,
  mode: CommitMode,
  push: boolean,
): Command | undefined {
  const empty = message.trim() === "";
  if (empty && mode !== "amend") return undefined;
  return gitCommand(environment, group, { verb: "commit", message, mode, push });
}

export function discardChangeCommand(environment: string, group: GroupId, change: FileChange): Command {
  return gitCommand(environment, group, { verb: "discard", change });
}

export function discardFolderCommand(environment: string, group: GroupId, folder: string): Command {
  return gitCommand(environment, group, { verb: "discard_folder", folder });
}

export function fetchCommand(environment: string, group: GroupId): Command {
  return gitCommand(environment, group, { verb: "fetch" });
}

export function pullCommand(environment: string, group: GroupId): Command {
  return gitCommand(environment, group, { verb: "pull" });
}

export function pushCommand(environment: string, group: GroupId): Command {
  return gitCommand(environment, group, { verb: "push" });
}

export function syncCommand(environment: string, group: GroupId): Command {
  return gitCommand(environment, group, { verb: "sync" });
}

export function checkOutCommand(environment: string, group: GroupId, branch: Branch): Command {
  return gitCommand(environment, group, { verb: "check_out", branch });
}

export function stashCommand(environment: string, group: GroupId): Command {
  return gitCommand(environment, group, { verb: "stash" });
}

export function popStashCommand(environment: string, group: GroupId): Command {
  return gitCommand(environment, group, { verb: "pop_stash" });
}

export function createBranchCommand(environment: string, group: GroupId, name: string): Command {
  return gitCommand(environment, group, { verb: "create_branch", name });
}

export function createTagCommand(environment: string, group: GroupId, name: string): Command {
  return gitCommand(environment, group, { verb: "create_tag", name });
}

export function deleteTagCommand(environment: string, group: GroupId, name: string): Command {
  return gitCommand(environment, group, { verb: "delete_tag", name });
}

export function pushTagsCommand(environment: string, group: GroupId): Command {
  return gitCommand(environment, group, { verb: "push_tags" });
}

export function openBranchWorktreeCommand(environment: string, group: GroupId, branch: Branch): Command {
  return gitCommand(environment, group, { verb: "open_branch_worktree", branch });
}

export function createWorktreeCommand(environment: string, group: GroupId, name: string): Command {
  return gitCommand(environment, group, { verb: "create_worktree", name });
}

export function removeWorktreeCommand(environment: string, group: GroupId): Command {
  return gitCommand(environment, group, { verb: "remove_worktree" });
}
