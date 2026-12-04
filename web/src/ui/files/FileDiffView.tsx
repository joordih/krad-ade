import { FileDiff } from "@pierre/diffs/react";
import type { DiffLineAnnotation } from "@pierre/diffs";
import { useEffect, useMemo, useState } from "react";
import type { FileChange } from "../../protocol/FileChange";
import type { FileView } from "../../protocol/FileView";
import type { Host } from "../../protocol/Host";
import { diffCaption, diffWithHeaders, parseDiffText, type ParsedDiff } from "../../state/diff";
import {
  commitDiffCommand,
  commitFilesCommand,
  MAX_REVERT_BYTES,
  readTextCommand,
  replaceTextCommand,
  workingDiffCommand,
} from "../../state/commands/repo";
import { refreshGitCommand } from "../../state/commands/git";
import { confirmDialog } from "../../state/dialogs";
import { absolutePath, changeForPath, groupGit } from "../../state/git";
import { blockAt, revertBlocks, revertedBlock, type RevertBlock, type RevertLine } from "../../state/revert";
import type { AppState, AppStore, RuntimeKey } from "../../state/store";
import { useDiffTheme } from "../highlight/diffsTheme";
import { Icon } from "../primitives/Icon";
import { sendCommand, warn } from "../primitives/send";
import { FileIcon } from "./FileIcon";
import { paletteFor } from "./fileIcons";
import { useSheetDark } from "./useSheetDark";

const SHORT_SHA = 8;
const ADDED_SIGN = "+";
const REMOVED_SIGN = "−";
const LOADING_TEXT = "Loading…";
const NO_CHANGES_TITLE = "No changes";
const NO_CHANGES_TEXT = "This file matches its last commit.";
const FAILED_TITLE = "Can't show the changes";
const SINGLE_COLUMN = "Show in one column";
const SIDE_BY_SIDE = "Show side by side";
const FOLD = "Fold the unchanged lines";
const UNFOLD = "Show the whole file";
const REVERT_BLOCK = "Revert this block";
const REVERT_QUESTION = "Revert this block?";
const REVERT_DETAIL = "The block goes back to the last commit. This cannot be undone.";
const STALE = "The file changed since its diff was read; try again.";
const FOLD_CONTEXT = 3;
const UNFOLDED_CONTEXT = 1_000_000;

type Loaded = { text: string; change: FileChange } | { error: string };

export function FileDiffView({
  store,
  state,
  runtime,
  environment,
  host,
  root,
  path,
  view,
  wide,
  group,
}: {
  store: AppStore;
  state: AppState;
  runtime: RuntimeKey;
  environment: string;
  host: Host;
  root: string;
  path: string;
  view: FileView;
  wide: boolean;
  group: number | undefined;
}) {
  const palette = paletteFor(state.views[runtime]?.snapshot?.settings.file_icon_colors, useSheetDark());
  const theme = useDiffTheme();
  const [loaded, setLoaded] = useState<Loaded | undefined>(undefined);
  const [split, setSplit] = useState(wide);
  const [folded, setFolded] = useState(false);
  const [notice, setNotice] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [reload, setReload] = useState(0);
  const [hovered, setHovered] = useState<RevertLine>();
  const commit = typeof view === "object" ? view.commit : undefined;
  const git = groupGit(state.views[runtime]?.snapshot?.git ?? [], host, root);
  const repo = git?.repo_root ?? root;
  const file = absolutePath(repo, path);
  const parsed: ParsedDiff | undefined = useMemo(
    () =>
      loaded && "text" in loaded
        ? parseDiffText(diffWithHeaders(loaded.text, loaded.change), `${environment}:${path}:${commit ?? "working"}`)
        : undefined,
    [loaded, environment, path, commit],
  );

  useEffect(() => {
    let live = true;
    setLoaded(undefined);
    const load = async () => {
      try {
        const change = commit ? await commitChange() : changeForPath(git, path);
        if (!change) return { error: NO_CHANGES_TITLE };
        const answer = await store.ask(
          runtime,
          commit ? commitDiffCommand(environment, repo, commit, change) : workingDiffCommand(environment, repo, change),
        );
        if (answer.kind === "diff") return { text: answer.text, change };
        return { error: answer.kind === "failed" ? answer.message : FAILED_TITLE };
      } catch (error) {
        return { error: error instanceof Error ? error.message : FAILED_TITLE };
      }
    };
    const commitChange = async (): Promise<FileChange | undefined> => {
      const answer = await store.ask(runtime, commitFilesCommand(environment, repo, commit ?? ""));
      return answer.kind === "commit_files" ? answer.files.find((file) => file.change.path === path)?.change : undefined;
    };
    void load().then((result) => {
      if (live) setLoaded(result);
    });
    return () => {
      live = false;
    };
  }, [store, runtime, environment, repo, path, commit, git, reload]);

  const blocks = useMemo(() => (parsed ? revertBlocks(parsed.file) : []), [parsed]);
  const canDrive = (store.client(runtime)?.permissions ?? []).includes("drive");
  const revertible = !commit && canDrive;

  async function revert(block: RevertBlock) {
    const confirmed = await confirmDialog({
      title: REVERT_QUESTION,
      detail: `${path}\n\n${REVERT_DETAIL}`,
      confirmLabel: "Revert",
      tone: "destructive",
    });
    if (!confirmed) return;
    setBusy(true);
    setNotice(undefined);
    try {
      const read = await store.ask(runtime, readTextCommand(environment, file, MAX_REVERT_BYTES));
      if (read.kind !== "text" || read.truncated) {
        setNotice(read.kind === "failed" ? read.message : STALE);
        return;
      }
      const next = revertedBlock(block, read.text);
      if (next === undefined) {
        setNotice(STALE);
        return;
      }
      const replaced = await store.ask(runtime, replaceTextCommand(environment, file, read.text, next));
      if (replaced.kind !== "text_replaced" || !replaced.replaced) {
        setNotice(replaced.kind === "failed" ? replaced.message : STALE);
        return;
      }
      if (group !== undefined) sendCommand(store, runtime, refreshGitCommand(environment, group));
      setReload((count) => count + 1);
    } catch (error) {
      warn(error);
      setNotice(error instanceof Error ? error.message : STALE);
    } finally {
      setBusy(false);
    }
  }

  function blockButton(block: RevertBlock) {
    return (
      <button
        className="round diff-revert-block"
        title={REVERT_BLOCK}
        aria-label={REVERT_BLOCK}
        disabled={busy}
        onClick={(event) => {
          event.stopPropagation();
          void revert(block);
        }}
      >
        <Icon name="arrow-turn-backward" size="xs" />
      </button>
    );
  }

  const annotations: DiffLineAnnotation<RevertBlock>[] = revertible
    ? blocks.map((block) =>
        block.removed.length > 0
          ? { side: "deletions" as const, lineNumber: block.deletionStart, metadata: block }
          : { side: "additions" as const, lineNumber: block.additionStart, metadata: block },
      )
    : [];

  const lines = parsed?.lines;
  const failed = loaded && "error" in loaded && loaded.error !== NO_CHANGES_TITLE;

  function body() {
    if (!loaded) return <div className="empty diff-empty">{LOADING_TEXT}</div>;
    if ("error" in loaded) {
      if (loaded.error === NO_CHANGES_TITLE) {
        return (
          <div className="empty diff-empty">
            <strong>{NO_CHANGES_TITLE}</strong>
            <span className="detail">{NO_CHANGES_TEXT}</span>
          </div>
        );
      }
      return (
        <div className="empty diff-empty">
          <strong>{FAILED_TITLE}</strong>
          <span className="detail">{loaded.error}</span>
        </div>
      );
    }
    if (!parsed) {
      return (
        <div className="empty diff-empty">
          <strong>{NO_CHANGES_TITLE}</strong>
          <span className="detail">{NO_CHANGES_TEXT}</span>
        </div>
      );
    }
    if (!theme) return <div className="empty diff-empty">{LOADING_TEXT}</div>;
    return (
      <FileDiff
        fileDiff={parsed.file}
        lineAnnotations={wide ? undefined : annotations}
        renderAnnotation={(annotation) => blockButton(annotation.metadata)}
        renderGutterUtility={
          revertible
            ? () => {
                const block = hovered ? blockAt(blocks, hovered) : undefined;
                return block ? blockButton(block) : null;
              }
            : undefined
        }
        options={{
          theme,
          diffStyle: split && wide ? "split" : "unified",
          overflow: wide ? "scroll" : "wrap",
          disableFileHeader: true,
          hunkSeparators: "line-info",
          enableGutterUtility: revertible,
          collapsedContextThreshold: folded ? FOLD_CONTEXT : UNFOLDED_CONTEXT,
          onLineEnter: (line) => setHovered({ lineNumber: line.lineNumber, side: line.annotationSide }),
          onLineLeave: () => undefined,
        }}
      />
    );
  }

  return (
    <section className="diff-view">
      <header className="diff-head">
        <FileIcon name={path.slice(path.lastIndexOf("/") + 1)} palette={palette} />
        <span className="diff-caption">{diffCaption(path, commit, SHORT_SHA)}</span>
        {lines && (
          <span className="diff-lines">
            <span className="side-added">{`${ADDED_SIGN}${lines.added}`}</span>
            <span className="side-removed">{`${REMOVED_SIGN}${lines.removed}`}</span>
          </span>
        )}
        {notice && <span className="diff-notice">{notice}</span>}
        <button
          className="round diff-fold"
          title={folded ? UNFOLD : FOLD}
          aria-label={folded ? UNFOLD : FOLD}
          onClick={() => setFolded((previous) => !previous)}
        >
          <Icon name={folded ? "arrow-expand-01" : "collapse-all"} size="sm" />
        </button>
        {wide && (
          <button
            className="round diff-mode"
            title={split ? SINGLE_COLUMN : SIDE_BY_SIDE}
            aria-label={split ? SINGLE_COLUMN : SIDE_BY_SIDE}
            onClick={() => setSplit((previous) => !previous)}
          >
            <Icon name={split ? "list-view" : "arrow-expand-01"} size="sm" />
          </button>
        )}
      </header>
      <div
      className={failed ? "diff-body failed" : "diff-body"}
      onMouseLeave={() => setHovered(undefined)}
    >
      {body()}
    </div>
    </section>
  );
}
