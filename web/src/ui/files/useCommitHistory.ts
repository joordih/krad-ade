import { useCallback, useEffect, useState } from "react";
import type { CommitFile } from "../../protocol/CommitFile";
import type { HistoryCommit } from "../../protocol/HistoryCommit";
import { commitFilesCommand, commitLogCommand } from "../../state/commands/repo";
import { historyRevisions } from "../../state/git";
import type { AppStore, RuntimeKey } from "../../state/store";
import type { GroupGit } from "../../protocol/GroupGit";

const LOAD_ERROR = "Can't load the history";

export type HistoryFiles = Record<string, CommitFile[] | string>;

export type CommitHistoryState = {
  commits: HistoryCommit[];
  loading: boolean;
  error: string | undefined;
  files: HistoryFiles;
  expanded: ReadonlySet<string>;
  refresh: () => void;
  toggle: (sha: string) => void;
};

export function useCommitHistory(
  store: AppStore,
  runtime: RuntimeKey,
  environment: string,
  repo: string | undefined,
  git: GroupGit | undefined,
  finished = 0,
): CommitHistoryState {
  const [commits, setCommits] = useState<HistoryCommit[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string>();
  const [files, setFiles] = useState<HistoryFiles>({});
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(() => new Set());
  const revisions = historyRevisions(git).join("|");
  const repoRoot = git?.repo_root ?? repo;

  const refresh = useCallback(() => {
    if (!repoRoot) return;
    let live = true;
    setLoading(true);
    setError(undefined);
    store
      .ask(runtime, commitLogCommand(environment, repoRoot, revisions.split("|")))
      .then((answer) => {
        if (!live) return;
        if (answer.kind === "commits") setCommits(answer.commits);
        else setError(answer.kind === "failed" ? answer.message : LOAD_ERROR);
      })
      .catch((reason: unknown) => {
        if (live) setError(reason instanceof Error ? reason.message : LOAD_ERROR);
      })
      .finally(() => {
        if (live) setLoading(false);
      });
  }, [store, runtime, environment, repoRoot, revisions, finished]);

  useEffect(() => {
    setFiles({});
    setExpanded(new Set());
  }, [repoRoot]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  const loadFiles = useCallback(
    (sha: string) => {
      if (!repoRoot) return;
      setFiles((previous) => ({ ...previous, [sha]: "Loading…" }));
      store
        .ask(runtime, commitFilesCommand(environment, repoRoot, sha))
        .then((answer) => {
          setFiles((previous) => ({
            ...previous,
            [sha]: answer.kind === "commit_files" ? answer.files : answer.kind === "failed" ? answer.message : LOAD_ERROR,
          }));
        })
        .catch((reason: unknown) => {
          setFiles((previous) => ({
            ...previous,
            [sha]: reason instanceof Error ? reason.message : LOAD_ERROR,
          }));
        });
    },
    [store, runtime, environment, repoRoot],
  );

  const toggle = useCallback(
    (sha: string) => {
      setExpanded((previous) => {
        const next = new Set(previous);
        if (next.has(sha)) next.delete(sha);
        else {
          next.add(sha);
          if (files[sha] === undefined) loadFiles(sha);
        }
        return next;
      });
    },
    [files, loadFiles],
  );

  return { commits, loading, error, files, expanded, refresh, toggle };
}
