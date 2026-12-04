import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import type { FilePatch } from "../../protocol/FilePatch";
import type { Hunk } from "../../protocol/Hunk";
import { toggleReviewedCommands, readSessionChangesCommand, revertChangesCommand, restartSessionChangesCommand } from "../../state/commands/changes";
import {
  canReview,
  canRevertFile,
  changesNote,
  changesOf,
  changesSummary,
  fileFingerprints,
  fileReviewed,
  hunkCount,
  hunkLabel,
  hunkRows,
  isReviewed,
  patchMark,
  patchStatusTone,
  sessionChangesKey,
  splitHunkRows,
  textHunks,
} from "../../state/changes";
import type { AppState, AppStore, RuntimeKey } from "../../state/store";
import { confirmDialog } from "../../state/dialogs";
import { Icon } from "../primitives/Icon";
import { sendCommand } from "../primitives/send";
import { FileIcon } from "../files/FileIcon";
import type { IconPaletteId } from "../files/fileIcons";
import { paletteFor } from "../files/fileIcons";
import { useSheetDark } from "../files/useSheetDark";

const TITLE = "Session changes";
const CLOSE = "Close";
const REFRESH = "Refresh";
const RESTART = "Start over from the files as they are now";
const LOADING = "Loading…";
const NO_REPOSITORY = "No repository";
const NO_REPOSITORY_TEXT = "This session's group is not in a git repository.";
const FAILED = "Can't show the session's changes";
const EMPTY = "No changes in this session";
const EMPTY_TEXT = "Files changed after the session started appear here.";
const ACCEPT = "Accept";
const ACCEPTED = "Accepted";
const ACCEPT_FILE = "Mark every change in this file as reviewed";
const ACCEPT_HUNK = "Mark this block as reviewed";
const UNACCEPT_HUNK = "Mark as not reviewed";
const REVERT_FILE = "Revert this file to how it was when the session started";
const REVERT_HUNK = "Revert this block to how it was when the session started";
const REVERT_FILE_QUESTION = "Revert this file?";
const REVERT_HUNK_QUESTION = "Revert this block?";
const DELETE_FILE_QUESTION = "Delete file?";
const REVERT_DETAIL = "The change goes back to how it was when the session started. This cannot be undone.";
const DELETE_FILE_DETAIL = "The file was added in this session, so it is deleted. This cannot be undone.";
const REVERT_LABEL = "Revert";
const DELETE_LABEL = "Delete";
const SIDE_BY_SIDE = "Show side by side";
const SINGLE_COLUMN = "Show in one column";
const ADDED_SIGN = "+";
const REMOVED_SIGN = "−";

function linesLabel(patch: FilePatch): string {
  const added = textHunks(patch).reduce((total, hunk) => total + hunkCount(hunk, "added"), 0);
  const removed = textHunks(patch).reduce((total, hunk) => total + hunkCount(hunk, "removed"), 0);
  return `${ADDED_SIGN}${added} ${REMOVED_SIGN}${removed}`;
}

function HunkBlock({
  patch,
  hunk,
  index,
  reviewed,
  canDrive,
  split,
  onToggle,
  onRevert,
}: {
  patch: FilePatch;
  hunk: Hunk;
  index: number;
  reviewed: boolean;
  canDrive: boolean;
  split: boolean;
  onToggle: (hunks: Hunk[]) => void;
  onRevert: (patch: FilePatch, hunk: number) => void;
}) {
  const rows = hunkRows(hunk);
  const pairs = splitHunkRows(hunk);
  const acceptedTitle = reviewed ? UNACCEPT_HUNK : ACCEPT_HUNK;
  return (
    <div className="hunk">
      {split ? (
        <div className="hunk-lines split">
          {pairs.map((pair, at) => (
            <span key={at} className="hunk-pair">
              <span className={pair.left ? `hunk-row half left ${pair.left.kind}` : "hunk-row half left empty"}>
                <span className="hunk-number">{pair.left?.old ?? ""}</span>
                <span className="hunk-text">{pair.left ? pair.left.text || " " : ""}</span>
              </span>
              <span className={pair.right ? `hunk-row half right ${pair.right.kind}` : "hunk-row half right empty"}>
                <span className="hunk-number">{pair.right?.new ?? ""}</span>
                <span className="hunk-text">{pair.right ? pair.right.text || " " : ""}</span>
              </span>
            </span>
          ))}
          {rows.some((row) => !row.newline) && <div className="hunk-note">No newline at end of file</div>}
        </div>
      ) : (
        <div className="hunk-lines">
          {rows.map((row, at) => (
            <div key={at} className={`hunk-row ${row.kind}`}>
              <span className="hunk-number">{row.old ?? ""}</span>
              <span className="hunk-number">{row.new ?? ""}</span>
              <span className="hunk-text">{row.text === "" ? " " : row.text}</span>
            </div>
          ))}
          {rows.some((row) => !row.newline) && <div className="hunk-note">No newline at end of file</div>}
        </div>
      )}
      <div className="hunk-foot">
        <span className="hunk-label">{hunkLabel(hunk)}</span>
        <span className="hunk-actions">
          <button
            className={reviewed ? "hunk-button accepted" : "hunk-button"}
            title={acceptedTitle}
            disabled={!canDrive}
            onClick={() => onToggle([hunk])}
          >
            <Icon name={reviewed ? "checkmark-circle-02" : "tick-02"} size="xs" />
            {reviewed ? ACCEPTED : ACCEPT}
          </button>
          <button
            className="round hunk-revert"
            title={REVERT_HUNK}
            aria-label={REVERT_HUNK}
            disabled={!canDrive}
            onClick={() => onRevert(patch, index)}
          >
            <Icon name="arrow-turn-backward" size="xs" />
          </button>
        </span>
      </div>
    </div>
  );
}

function FileBlock({
  patch,
  reviewed,
  palette,
  canDrive,
  split,
  collapsed,
  onToggleCollapse,
  onToggleReviewed,
  onRevert,
}: {
  patch: FilePatch;
  reviewed: readonly number[];
  palette: IconPaletteId;
  canDrive: boolean;
  split: boolean;
  collapsed: boolean;
  onToggleCollapse: () => void;
  onToggleReviewed: (patch: FilePatch, hunks: Hunk[]) => void;
  onRevert: (patch: FilePatch, hunk: number | null) => void;
}) {
  const name = patch.path.slice(patch.path.lastIndexOf("/") + 1);
  const folder = patch.path.slice(0, Math.max(0, patch.path.lastIndexOf("/")));
  const hunks = textHunks(patch);
  const complete = fileReviewed(patch, reviewed);
  const note = changesNote(patch);
  const toggleFile = () => onToggleReviewed(patch, hunks);
  return (
    <section className="session-file">
      <header className="session-file-head">
        {hunks.length > 0 && (
          <button
            className={collapsed ? "round collapse" : "round collapse open"}
            title={collapsed ? "Show changes" : "Hide changes"}
            aria-label={collapsed ? "Show changes" : "Hide changes"}
            onClick={onToggleCollapse}
          >
            <Icon name="arrow-down-01" size="xs" />
          </button>
        )}
        <FileIcon name={name} palette={palette} />
        <span className={complete ? "session-file-name reviewed" : "session-file-name"}>{name}</span>
        {folder && <span className="change-folder">{folder}</span>}
        <span className={`change-mark ${patchStatusTone(patch)}`}>{patchMark(patch)}</span>
        <span className="change-lines">{linesLabel(patch)}</span>
        <span className="session-file-actions">
          {canReview(patch) && (
            <button
              className={complete ? "hunk-button accepted" : "hunk-button"}
              title={ACCEPT_FILE}
              disabled={!canDrive}
              onClick={toggleFile}
            >
              <Icon name={complete ? "checkmark-circle-02" : "tick-02"} size="xs" />
              {complete ? ACCEPTED : ACCEPT}
            </button>
          )}
          {canRevertFile(patch) && (
            <button
              className="round"
              title={REVERT_FILE}
              aria-label={REVERT_FILE}
              disabled={!canDrive}
              onClick={() => onRevert(patch, null)}
            >
              <Icon name="arrow-turn-backward" size="xs" />
            </button>
          )}
        </span>
      </header>
      {!collapsed && note && <div className="session-note">{note}</div>}
      {!collapsed &&
        hunks.map((hunk, index) => (
          <HunkBlock
            key={hunk.fingerprint}
            patch={patch}
            hunk={hunk}
            index={index}
            reviewed={isReviewed(hunk, reviewed)}
            canDrive={canDrive}
            split={split}
            onToggle={(picked) => onToggleReviewed(patch, picked)}
            onRevert={onRevert}
          />
        ))}
    </section>
  );
}

export function SessionChangesSheet({
  store,
  state,
  runtime,
  environment,
  session,
  name,
  wide,
  onClose,
}: {
  store: AppStore;
  state: AppState;
  runtime: RuntimeKey;
  environment: string;
  session: number;
  name: string;
  wide: boolean;
  onClose: () => void;
}) {
  const view = state.views[runtime];
  const read = view?.changes[sessionChangesKey(environment, session)];
  const finished = view?.finished ?? 0;
  const files = changesOf(read);
  const reviewed =
    view?.environments.find((known) => known.name === environment)?.sessions?.find((known) => known.id === session)?.changes
      ?.reviewed ?? [];
  const palette = paletteFor(view?.snapshot?.settings.file_icon_colors, useSheetDark());
  const permissions = store.client(runtime)?.permissions ?? [];
  const canDrive = permissions.includes("drive");
  const [toggledCollapse, setToggledCollapse] = useState<ReadonlySet<string>>(() => new Set());
  const [split, setSplit] = useState(wide);

  useEffect(() => {
    sendCommand(store, runtime, readSessionChangesCommand(environment, session));
  }, [store, runtime, environment, session, finished]);

  function reload() {
    sendCommand(store, runtime, readSessionChangesCommand(environment, session));
  }

  function toggleReviewed(patch: FilePatch, hunks: Hunk[]) {
    const prints = hunks.length > 0 ? hunks.map((hunk) => hunk.fingerprint) : fileFingerprints(patch);
    const complete = prints.every((print) => reviewed.includes(print));
    sendCommand(store, runtime, toggleReviewedCommands(environment, session, prints, complete));
  }

  async function revert(patch: FilePatch, hunk: number | null) {
    const deleting = hunk === null && patch.status === "added";
    const question = hunk === null ? (deleting ? DELETE_FILE_QUESTION : REVERT_FILE_QUESTION) : REVERT_HUNK_QUESTION;
    const confirmed = await confirmDialog({
      title: question,
      detail: deleting ? DELETE_FILE_DETAIL : REVERT_DETAIL,
      confirmLabel: deleting ? DELETE_LABEL : REVERT_LABEL,
      tone: "destructive",
    });
    if (!confirmed) return;
    sendCommand(store, runtime, revertChangesCommand(environment, session, patch, hunk));
  }

  function body() {
    if (!read) return <div className="empty session-empty">{LOADING}</div>;
    if (read.read === "no_repository") {
      return (
        <div className="empty session-empty">
          <strong>{NO_REPOSITORY}</strong>
          <span className="detail">{NO_REPOSITORY_TEXT}</span>
        </div>
      );
    }
    if (read.read === "failed") {
      return (
        <div className="empty session-empty">
          <strong>{FAILED}</strong>
          <span className="detail">{read.message}</span>
        </div>
      );
    }
    if (read.files.length === 0) {
      return (
        <div className="empty session-empty">
          <strong>{EMPTY}</strong>
          <span className="detail">{EMPTY_TEXT}</span>
        </div>
      );
    }
    return (
      <div className="session-files">
        {read.files.map((patch) => (
          <FileBlock
            key={patch.path}
            patch={patch}
            reviewed={reviewed}
            palette={palette}
            canDrive={canDrive}
            split={split}
            collapsed={toggledCollapse.has(patch.path) !== (patch.status === "added")}
            onToggleCollapse={() =>
              setToggledCollapse((previous) => {
                const next = new Set(previous);
                if (next.has(patch.path)) next.delete(patch.path);
                else next.add(patch.path);
                return next;
              })
            }
            onToggleReviewed={toggleReviewed}
            onRevert={revert}
          />
        ))}
      </div>
    );
  }

  const dialog = (
    <div className={wide ? "session-sheet-overlay" : "session-sheet-overlay phone"} role="presentation">
      <div className={wide ? "session-sheet" : "session-sheet phone"} role="dialog" aria-modal="true" aria-label={TITLE}>
        <header className="session-sheet-head">
          <div className="session-sheet-title">
            <strong>{TITLE}</strong>
            <span className="detail">{name}</span>
          </div>
          <div className="session-sheet-tools">
            <span className="session-summary">{read?.read === "ready" ? changesSummary(files, reviewed) : ""}</span>
            {wide && (
              <button
                className="round"
                title={split ? SINGLE_COLUMN : SIDE_BY_SIDE}
                aria-label={split ? SINGLE_COLUMN : SIDE_BY_SIDE}
                onClick={() => setSplit((previous) => !previous)}
              >
                <Icon name={split ? "list-view" : "arrow-expand-01"} size="sm" />
              </button>
            )}
            <button
              className="round"
              title={RESTART}
              aria-label={RESTART}
              disabled={!canDrive}
              onClick={() => sendCommand(store, runtime, restartSessionChangesCommand(environment, session))}
            >
              <Icon name="arrow-turn-backward" size="sm" />
            </button>
            <button className="round" title={REFRESH} aria-label={REFRESH} onClick={reload}>
              <Icon name="refresh" size="sm" />
            </button>
            <button className="round" title={CLOSE} aria-label={CLOSE} onClick={onClose}>
              <Icon name="cancel-01" size="sm" />
            </button>
          </div>
        </header>
        <div className="session-sheet-body">{body()}</div>
      </div>
    </div>
  );
  return createPortal(dialog, document.body);
}
