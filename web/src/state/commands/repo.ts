import type { CommitSha } from "../../protocol/CommitSha";
import type { Command } from "../../protocol/Command";
import type { DiffOf } from "../../protocol/DiffOf";
import type { FileChange } from "../../protocol/FileChange";
import type { RepoAsk } from "../../protocol/RepoAsk";

export const HISTORY_LIMIT = 400;

export function repoCommand(environment: string, ask: RepoAsk): Command {
  return { area: "repo", environment, ask };
}

export function commitLogCommand(
  environment: string,
  repo: string,
  revisions: readonly string[],
  limit = HISTORY_LIMIT,
): Command {
  return repoCommand(environment, { verb: "commit_log", repo, revisions: [...revisions], limit });
}

export function commitFilesCommand(environment: string, repo: string, sha: CommitSha): Command {
  return repoCommand(environment, { verb: "commit_files", repo, sha });
}

export function workingDiffCommand(environment: string, repo: string, change: FileChange): Command {
  return repoCommand(environment, { verb: "diff", repo, of: { kind: "working", change } });
}

export function commitDiffCommand(
  environment: string,
  repo: string,
  sha: CommitSha,
  change: FileChange,
): Command {
  return repoCommand(environment, { verb: "diff", repo, of: { kind: "commit", sha, change } });
}

export function diffCommand(environment: string, repo: string, of: DiffOf): Command {
  return repoCommand(environment, { verb: "diff", repo, of });
}

export const MAX_REVERT_BYTES = 8 * 1024 * 1024;

export function readTextCommand(environment: string, path: string, maxBytes = MAX_REVERT_BYTES): Command {
  return repoCommand(environment, { verb: "read_text", path, max_bytes: maxBytes });
}

export function replaceTextCommand(
  environment: string,
  path: string,
  expected: string,
  text: string,
): Command {
  return repoCommand(environment, { verb: "replace_text", path, expected, text });
}
