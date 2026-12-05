import type { DiffLineAnnotation } from "@pierre/diffs";
import { FileDiff } from "@pierre/diffs/react";
import { useEffect, useMemo, useState } from "react";
import type { Change } from "../../protocol/Change";
import type { Discussion } from "../../protocol/Discussion";
import { parseDiffText } from "../../state/diff";
import {
  changeCaption,
  changePatch,
  fileBase,
  threadsForFile,
  type ReviewWords,
  type ThreadPlacement,
} from "../../state/review";
import { useDiffTheme } from "../highlight/diffsTheme";
import { Icon } from "../primitives/Icon";
import { FileIcon } from "../files/FileIcon";
import { paletteFor } from "../files/fileIcons";
import { useSheetDark } from "../files/useSheetDark";
import type { AppState } from "../../state/store";
import type { RuntimeKey } from "../../state/runtimes";
import type { ReviewActions } from "./types";
import { ReviewThread } from "./ReviewThread";

const FILES = "Files";
const NO_CHANGES = "No changes.";
const LOADING = "Loading…";
const SINGLE_COLUMN = "Show in one column";
const SIDE_BY_SIDE = "Show side by side";
const ADDED_SIGN = "+";
const REMOVED_SIGN = "−";
const LINE_COMMENT = "Comment on this line…";
const COMMENT_FILE = "Comment on this file";
const SEND = "Comment";
const CANCEL = "Cancel";
const FOLD_CONTEXT = 6;
const UNFOLDED_CONTEXT = 1_000_000;

type LineNote = { path: string; line: number };

function pathFor(change: Change, side: "additions" | "deletions"): string {
  return side === "deletions" ? change.old_path : change.new_path;
}

export function ReviewChanges({
  changes,
  discussions,
  words,
  canWrite,
  wide,
  state,
  runtime,
  expanded,
  onExpand,
  actions,
}: {
  changes: readonly Change[];
  discussions: readonly Discussion[];
  words: ReviewWords;
  canWrite: boolean;
  wide: boolean;
  state: AppState;
  runtime: RuntimeKey;
  expanded: ReadonlySet<string>;
  onExpand: (id: string) => void;
  actions: ReviewActions;
}) {
  const theme = useDiffTheme();
  const palette = paletteFor(state.views[runtime]?.snapshot?.settings.file_icon_colors, useSheetDark());
  const [index, setIndex] = useState(0);
  const [split, setSplit] = useState(wide);
  const [folded, setFolded] = useState(false);
  const [hovered, setHovered] = useState<{ lineNumber: number; side: "additions" | "deletions" }>();
  const [lineNote, setLineNote] = useState<LineNote>();
  const [lineDraft, setLineDraft] = useState("");

  useEffect(() => {
    if (index >= changes.length) setIndex(0);
  }, [changes.length, index]);

  const parsed = useMemo(
    () =>
      changes.map((change, at) =>
        parseDiffText(
          changePatch(change),
          `${at}:${change.new_path}:${change.diff.length}:${change.diff.slice(-16)}`,
        ),
      ),
    [changes],
  );
  const change = changes[index];
  const selected = parsed[index];

  const threads = useMemo(() => {
    if (!change) return [];
    const paths = change.old_path === change.new_path ? [change.new_path] : [change.new_path, change.old_path];
    const found = paths.flatMap((path) => threadsForFile(discussions, path));
    const seen = new Set<string>();
    return found.filter((placement) => {
      if (seen.has(placement.discussion.id)) return false;
      seen.add(placement.discussion.id);
      return true;
    });
  }, [change, discussions]);

  const annotations: DiffLineAnnotation<ThreadPlacement>[] = threads.map((placement) => ({
    side: placement.side,
    lineNumber: placement.lineNumber,
    metadata: placement,
  }));

  function submitLine() {
    if (!lineNote) return;
    const body = lineDraft.trim();
    if (body === "") return;
    actions.lineComment(lineNote.path, lineNote.line, body);
    setLineNote(undefined);
    setLineDraft("");
  }

  function gutter() {
    if (!canWrite || !hovered || !change) return null;
    return (
      <button
        className="round diff-revert-block"
        type="button"
        title={LINE_COMMENT}
        aria-label={LINE_COMMENT}
        onClick={(event) => {
          event.stopPropagation();
          setLineNote({ path: pathFor(change, hovered.side), line: hovered.lineNumber });
          setLineDraft("");
        }}
      >
        <Icon name="comment-01" size="xs" />
      </button>
    );
  }

  function diffBody() {
    if (!change) return <p className="empty review-changes-empty">{NO_CHANGES}</p>;
    if (!theme) return <p className="empty review-changes-empty">{LOADING}</p>;
    if (!selected) {
      return (
        <div className="empty review-changes-empty">
          <strong>{NO_CHANGES}</strong>
        </div>
      );
    }
    return (
      <FileDiff
        fileDiff={selected.file}
        lineAnnotations={annotations}
        renderAnnotation={(annotation) => (
          <ReviewThread
            discussion={annotation.metadata.discussion}
            placement={annotation.metadata}
            expanded={expanded.has(annotation.metadata.discussion.id)}
            canWrite={canWrite}
            wide={wide}
            onToggle={() => onExpand(annotation.metadata.discussion.id)}
            onReply={(body) => actions.reply(annotation.metadata.discussion.id, body)}
            onResolve={() => actions.resolve(annotation.metadata.discussion.id)}
          />
        )}
        renderGutterUtility={canWrite ? gutter : undefined}
        options={{
          theme,
          diffStyle: split && wide ? "split" : "unified",
          overflow: wide ? "scroll" : "wrap",
          disableFileHeader: true,
          hunkSeparators: "line-info",
          enableGutterUtility: canWrite,
          collapsedContextThreshold: folded ? FOLD_CONTEXT : UNFOLDED_CONTEXT,
          onLineEnter: (line) =>
            setHovered({ lineNumber: line.lineNumber, side: line.annotationSide === "deletions" ? "deletions" : "additions" }),
          onLineLeave: () => setHovered(undefined),
        }}
      />
    );
  }

  return (
    <div className="review-changes">
      <aside className="review-file-rail" aria-label={FILES}>
        {changes.length === 0 && <p className="detail review-file-empty">{NO_CHANGES}</p>}
        {changes.map((file, at) => {
          const counts = parsed[at];
          return (
            <button
              key={`${file.old_path}:${file.new_path}:${at}`}
              className={`review-file${at === index ? " active" : ""}`}
              type="button"
              aria-current={at === index}
              onClick={() => setIndex(at)}
            >
              <FileIcon name={fileBase(file.new_path)} palette={palette} />
              <span className="review-file-name">{fileBase(file.new_path)}</span>
              {counts && (
                <span className="review-file-lines">
                  <span className="side-added">{`${ADDED_SIGN}${counts.lines.added}`}</span>
                  <span className="side-removed">{`${REMOVED_SIGN}${counts.lines.removed}`}</span>
                </span>
              )}
            </button>
          );
        })}
      </aside>
      <section className="review-diff">
        <header className="review-diff-head">
          <FileIcon name={fileBase(change?.new_path ?? "")} palette={palette} />
          <span className="review-diff-caption">{change ? changeCaption(change) : ""}</span>
          <span className="review-diff-source">{words.diffFrom}</span>
          {canWrite && change && (
            <button
              className="round"
              type="button"
              title={COMMENT_FILE}
              aria-label={COMMENT_FILE}
              onClick={() => {
                setLineNote({ path: change.new_path, line: 1 });
                setLineDraft("");
              }}
            >
              <Icon name="comment-01" size="sm" />
            </button>
          )}
          <button
            className="round"
            type="button"
            title={folded ? "Show the whole file" : "Fold the unchanged lines"}
            aria-label={folded ? "Show the whole file" : "Fold the unchanged lines"}
            onClick={() => setFolded((value) => !value)}
          >
            <Icon name={folded ? "arrow-expand-01" : "collapse-all"} size="sm" />
          </button>
          {wide && (
            <button
              className="round"
              type="button"
              title={split ? SINGLE_COLUMN : SIDE_BY_SIDE}
              aria-label={split ? SINGLE_COLUMN : SIDE_BY_SIDE}
              onClick={() => setSplit((value) => !value)}
            >
              <Icon name={split ? "list-view" : "arrow-expand-01"} size="sm" />
            </button>
          )}
        </header>
        {lineNote && (
          <div className="review-line-compose">
            <div className="review-line-place">
            <span>{lineNote.path}</span>
            <input
              className="review-line-number"
              type="number"
              min={1}
              value={lineNote.line}
              aria-label="Line"
              onChange={(event) => {
                const line = Math.max(1, Number(event.target.value));
                setLineNote({ path: lineNote.path, line });
              }}
            />
          </div>
            <textarea
              className="review-comment-input"
              value={lineDraft}
              rows={2}
              placeholder={LINE_COMMENT}
              aria-label={LINE_COMMENT}
              onChange={(event) => setLineDraft(event.target.value)}
            />
            <div className="review-line-actions">
              <button className="button" type="button" onClick={() => setLineNote(undefined)}>
                {CANCEL}
              </button>
              <button className="button primary" type="button" disabled={lineDraft.trim() === ""} onClick={submitLine}>
                {SEND}
              </button>
            </div>
          </div>
        )}
        <div className="review-diff-body">{diffBody()}</div>
      </section>
    </div>
  );
}
