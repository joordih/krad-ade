import { useState, type CSSProperties } from "react";
import type { FileChange } from "../../protocol/FileChange";
import type { FileOpening } from "../../protocol/FileOpening";
import type { FileView } from "../../protocol/FileView";
import type { GroupGit } from "../../protocol/GroupGit";
import type { TerminalGroup } from "../../protocol/TerminalGroup";
import type { HistoryCommit } from "../../protocol/HistoryCommit";
import type { LineCount } from "../../protocol/LineCount";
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
  openBranchWorktreeCommand,
  popStashCommand,
  pullCommand,
  pushCommand,
  pushTagsCommand,
  refreshGitCommand,
  stageAllCommand,
  stageChangesCommand,
  stashCommand,
  syncCommand,
  unstageAllCommand,
  unstageChangesCommand,
} from "../../state/commands/git";
import { branchCaption, changeFolder, changeMark, changeMenuLabel, changeSections, shownLines } from "../../state/git";
import { confirmDialog } from "../../state/dialogs";
import { commitAge, commitTooltip, labelName, labelTone, visibleLabels } from "../../state/history";
import { changeTree, collapseAll as collapseFolders, folderFiles, readLayout, treeRows, writeLayout, type ChangeLayout, type FolderNode } from "../../state/changeTree";
import { commitGraph, type GraphRow } from "../../state/graph";
import type { AppState, AppStore, RuntimeKey } from "../../state/store";
import { Icon } from "../primitives/Icon";
import { MenuItem, MenuSeparator, MenuSurface, MenuTrigger, useMenu } from "../primitives/Menu";
import { sendCommand, warn } from "../primitives/send";
import type { IconPaletteId } from "./fileIcons";
import { FileIcon } from "./FileIcon";
import { SessionChangesSheet } from "../session/SessionChangesSheet";
import { BranchSwitcher, NameDialog } from "./ChangesDialogs";
import { HistoryGraph } from "./HistoryGraph";
import { useCommitHistory, type HistoryFiles } from "./useCommitHistory";

const ADDED_SIGN = "+";
const REMOVED_SIGN = "−";
const NO_REPOSITORY_TITLE = "No repository";
const NO_REPOSITORY_TEXT = "The selected group's folder is not a git repository.";
const NO_CHANGES_TITLE = "No changes";
const NO_CHANGES_TEXT = "The working tree matches the last commit.";
const BRANCH_TITLE = "Switch branch";
const REVIEW_TITLE = "Review session changes";
const REFRESH_TITLE = "Refresh";
const MORE_TITLE = "More git actions";
const COMMIT_LABEL = "Commit";
const COMMIT_PUSH_LABEL = "Commit & Push";
const COMMIT_AMEND_LABEL = "Commit (Amend)";
const COMMIT_MENU_TITLE = "Commit options";
const MESSAGE_PLACEHOLDER = "Message (⌘↩ to commit)";
const MESSAGE_PLACEHOLDER_OTHER = "Message (Ctrl+Enter to commit)";
const MESSAGE_REQUIRED = "Type a commit message first";
const COMMITTED = "Committed";
const COMMITTED_PUSHED = "Committed and pushed";
const HISTORY_TITLE = "HISTORY";
const HISTORY_RELOAD = "Reload the history";
const HISTORY_LOADING = "Loading…";
const CHANGES_LOADING = "Loading…";
const HISTORY_EMPTY = "No commits yet.";
const NO_FILES = "No files changed";
const COPY_PATH = "Copy path";
const COMMIT_MENU = "Commit";
const COPY_HASH = "Copy commit hash";
const COPY_MESSAGE = "Copy commit message";
const OPEN_CHANGES = "Open changes";
const STAGE = "Stage changes";
const UNSTAGE = "Unstage changes";
const STAGE_ALL = "Stage all changes";
const UNSTAGE_ALL = "Unstage all changes";
const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);
const VIEW_AS_TREE = "View as tree";
const VIEW_AS_LIST = "View as list";
const COLLAPSE_ALL = "Collapse all";
const DISCARD_FOLDER = "Discard folder changes";
const DISCARD_FOLDER_TITLE = "Discard the folder's changes?";
const DISCARD_FOLDER_ONE =
  "1 file in this folder goes back to the last commit; files git does not track are deleted, ignored files are kept. This cannot be undone.";
const DISCARD_FOLDER_MANY =
  "files in this folder go back to the last commit; files git does not track are deleted, ignored files are kept. This cannot be undone.";
const DISCARD_FILE_TITLE = "Discard changes?";
const DISCARD_FILE_DETAIL = "Its changes are lost. This cannot be undone.";
const DELETE_FILE_TITLE = "Delete file?";
const DELETE_FILE_DETAIL = "The file is not tracked, so it is deleted. This cannot be undone.";
const CHECKOUT_TO = "Checkout to…";
const CREATE_BRANCH = "Create branch…";
const NEW_BRANCH = "New branch";
const NEW_TAG = "New tag";
const CREATE_TAG = "Create tag…";
const PUSH_TAGS = "Push tags";
const DELETE_TAG = "Delete a tag";
const TAGS = "Tags";

function SectionHeader({
  label,
  count,
  stage,
  canDrive,
  collapsed,
  onToggle,
  onStageAll,
}: {
  label: string;
  count: number;
  stage: boolean;
  canDrive: boolean;
  collapsed: boolean;
  onToggle: () => void;
  onStageAll: () => void;
}) {
  const title = stage ? STAGE_ALL : UNSTAGE_ALL;
  return (
    <div className="change-section-head">
      <button
        className={collapsed ? "round change-section-toggle" : "round change-section-toggle open"}
        title={collapsed ? "Show changes" : "Hide changes"}
        aria-label={collapsed ? "Show changes" : "Hide changes"}
        aria-expanded={!collapsed}
        onClick={onToggle}
      >
        <Icon name="arrow-down-01" size="xs" />
      </button>
      <span>{label}</span>
      <span className="change-section-count">{count}</span>
      {canDrive && (
        <button className="round change-row-action" title={title} aria-label={title} onClick={onStageAll}>
          <Icon name={stage ? "arrow-down-01" : "arrow-turn-backward"} size="xs" />
        </button>
      )}
    </div>
  );
}

function ChangeRow({
  path,
  change,
  lines,
  palette,
  selected,
  staged,
  canDrive,
  onOpen,
  onStage,
  onDiscard,
  onMenu,
  depth = 0,
}: {
  path: string;
  change: FileChange;
  lines: LineCount | undefined;
  palette: IconPaletteId;
  selected: boolean;
  staged: boolean;
  canDrive: boolean;
  onOpen: (path: string, view: FileView, opening: FileOpening) => void;
  onStage: () => void;
  onDiscard: () => void;
  onMenu: () => void;
  depth?: number;
}) {
  const name = path.slice(path.lastIndexOf("/") + 1);
  const folder = changeFolder(path);
  const stageTitle = staged ? UNSTAGE : STAGE;
  const discardTitle = changeMenuLabel(change);
  const counts = lines ? shownLines(lines) : undefined;
  return (
    <div
      className={selected ? "change-row selected" : "change-row"}
      style={depth > 0 ? ({ "--change-depth": depth } as CSSProperties) : undefined}
      role="button"
      tabIndex={0}
      onClick={() => onOpen(path, "changes", "preview")}
      onDoubleClick={() => onOpen(path, "changes", "pinned")}
      onContextMenu={(event) => {
        event.preventDefault();
        onMenu();
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter") onOpen(path, "changes", "preview");
      }}
    >
      <FileIcon name={name} palette={palette} />
      <span className={`change-name ${change.kind === "untracked" ? "added" : change.kind}`}>{name}</span>
      {folder && <span className="change-folder">{folder}</span>}
      {counts && (counts.added !== undefined || counts.removed !== undefined) && (
        <span className="change-lines">
          {counts.added !== undefined && <span className="side-added">{`${ADDED_SIGN}${counts.added}`}</span>}
          {counts.removed !== undefined && (
            <span className="side-removed">{`${REMOVED_SIGN}${counts.removed}`}</span>
          )}
        </span>
      )}
      {canDrive && (
        <span className="change-row-actions">
          <button
            className="round change-row-action"
            title={stageTitle}
            aria-label={stageTitle}
            onClick={(event) => {
              event.stopPropagation();
              onStage();
            }}
          >
            <Icon name={staged ? "arrow-turn-backward" : "arrow-down-01"} size="xs" />
          </button>
          <button
            className="round change-row-action"
            title={discardTitle}
            aria-label={discardTitle}
            onClick={(event) => {
              event.stopPropagation();
              onDiscard();
            }}
          >
            <Icon name="cancel-01" size="xs" />
          </button>
        </span>
      )}
      <span className={`change-mark ${change.kind}`}>{changeMark(change.kind)}</span>
    </div>
  );
}

function FolderRow({
  folder,
  depth,
  expanded,
  canDrive,
  onToggle,
  onDiscard,
}: {
  folder: FolderNode;
  depth: number;
  expanded: boolean;
  canDrive: boolean;
  onToggle: () => void;
  onDiscard: () => void;
}) {
  const count = folderFiles(folder).length;
  return (
    <div
      className="change-row change-folder-row"
      style={{ "--change-depth": depth } as CSSProperties}
      role="button"
      tabIndex={0}
      onClick={onToggle}
      onKeyDown={(event) => {
        if (event.key === "Enter") onToggle();
      }}
    >
      <span className={expanded ? "change-folder-chevron open" : "change-folder-chevron"}>
        <Icon name="arrow-down-01" size="xs" />
      </span>
      <Icon name="folder-01" size="sm" />
      <span className="change-folder-name">{folder.name}</span>
      <span className="change-section-count">{count}</span>
      {canDrive && (
        <span className="change-row-actions">
          <button
            className="round change-row-action"
            title={DISCARD_FOLDER}
            aria-label={DISCARD_FOLDER}
            onClick={(event) => {
              event.stopPropagation();
              onDiscard();
            }}
          >
            <Icon name="cancel-01" size="xs" />
          </button>
        </span>
      )}
    </div>
  );
}

function CommitBox({
  message,
  notice,
  canDrive,
  onMessage,
  onCommit,
  wide,
}: {
  message: string;
  notice: string | undefined;
  canDrive: boolean;
  onMessage: (message: string) => void;
  onCommit: (push: boolean, amend: boolean) => void;
  wide: boolean;
}) {
  const menu = useMenu();
  const [warning, setWarning] = useState(false);
  const placeholder = isMac ? MESSAGE_PLACEHOLDER : MESSAGE_PLACEHOLDER_OTHER;

  function submit(push: boolean, amend: boolean, close?: () => void) {
    if (message.trim() === "" && !amend) {
      setWarning(true);
      close?.();
      return;
    }
    setWarning(false);
    onCommit(push, amend);
    close?.();
  }

  return (
    <div className="commit-box">
      <textarea
        className="commit-message"
        rows={1}
        placeholder={placeholder}
        value={message}
        disabled={!canDrive}
        onChange={(event) => {
          setWarning(false);
          onMessage(event.target.value);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
            event.preventDefault();
            submit(false, false);
          }
        }}
      />
      {warning && <span className="commit-warning">{MESSAGE_REQUIRED}</span>}
      {notice && !warning && <span className="commit-notice">{notice}</span>}
      <div className="commit-actions">
        <button className="primary commit-button" disabled={!canDrive} onClick={() => submit(false, false)}>
          <Icon name="tick-02" size="sm" />
          {COMMIT_LABEL}
        </button>
        <MenuTrigger title={COMMIT_MENU_TITLE} onClick={menu.show} className="commit-more" icon="arrow-down-01" />
      </div>
      {menu.open && (
        <MenuSurface title={COMMIT_MENU_TITLE} wide={wide} onClose={menu.close} className="git-menu">
          {(close) => (
            <>
              <MenuItem icon="tick-02" label={COMMIT_LABEL} onPick={() => submit(false, false, close)} />
              <MenuItem icon="tick-02" label={COMMIT_PUSH_LABEL} onPick={() => submit(true, false, close)} />
              <MenuItem icon="tick-02" label={COMMIT_AMEND_LABEL} onPick={() => submit(false, true, close)} />
            </>
          )}
        </MenuSurface>
      )}
    </div>
  );
}

function HistoryFileRow({
  file,
  palette,
  sha,
  onOpen,
}: {
  file: { change: FileChange; lines: LineCount };
  palette: IconPaletteId;
  sha: string;
  onOpen: (path: string, view: FileView, opening: FileOpening) => void;
}) {
  const name = file.change.path.slice(file.change.path.lastIndexOf("/") + 1);
  const folder = changeFolder(file.change.path);
  const counts = shownLines(file.lines);
  const view: FileView = { commit: sha };
  return (
    <div
      className="change-row history-file"
      role="button"
      tabIndex={0}
      onClick={() => onOpen(file.change.path, view, "preview")}
      onDoubleClick={() => onOpen(file.change.path, view, "pinned")}
      onKeyDown={(event) => {
        if (event.key === "Enter") onOpen(file.change.path, view, "preview");
      }}
    >
      <FileIcon name={name} palette={palette} />
      <span className={`change-name ${file.change.kind === "untracked" ? "added" : file.change.kind}`}>{name}</span>
      {folder && <span className="change-folder">{folder}</span>}
      {(counts.added !== undefined || counts.removed !== undefined) && (
        <span className="change-lines">
          {counts.added !== undefined && <span className="side-added">{`${ADDED_SIGN}${counts.added}`}</span>}
          {counts.removed !== undefined && (
            <span className="side-removed">{`${REMOVED_SIGN}${counts.removed}`}</span>
          )}
        </span>
      )}
      <span className={`change-mark ${file.change.kind}`}>{changeMark(file.change.kind)}</span>
    </div>
  );
}

function HistoryCommitRow({
  commit,
  files,
  expanded,
  palette,
  wide,
  graph,
  onToggle,
  onOpen,
}: {
  commit: HistoryCommit;
  files: HistoryFiles[string] | undefined;
  expanded: boolean;
  palette: IconPaletteId;
  wide: boolean;
  graph: GraphRow | undefined;
  onToggle: () => void;
  onOpen: (path: string, view: FileView, opening: FileOpening) => void;
}) {
  const menu = useMenu();
  return (
    <div className={expanded ? "history-commit expanded" : "history-commit"}>
      <button
        className="history-commit-head"
        title={commitTooltip(commit)}
        onClick={onToggle}
        onContextMenu={(event) => {
          event.preventDefault();
          menu.show();
        }}
      >
        <HistoryGraph row={graph} />
        <span className="history-subject">{commit.subject}</span>
        <span className="history-labels">
          {visibleLabels(commit.labels).map((label, at) => (
            <span key={`${labelName(label)}-${at}`} className={`history-label ${labelTone(label)}`}>
              {labelName(label)}
            </span>
          ))}
        </span>
        <span className="history-age">{commitAge(commit.time)}</span>
      </button>
      {menu.open && (
        <MenuSurface title={COMMIT_MENU} wide={wide} onClose={menu.close} className="git-menu">
          {(close) => (
            <>
              <MenuItem
                label={COPY_HASH}
                onPick={() => {
                  void navigator.clipboard?.writeText(commit.sha);
                  close();
                }}
              />
              <MenuItem
                label={COPY_MESSAGE}
                onPick={() => {
                  void navigator.clipboard?.writeText(commit.subject);
                  close();
                }}
              />
            </>
          )}
        </MenuSurface>
      )}
      {expanded && (
        <div className="history-files">
          {files === undefined && <span className="history-note">{HISTORY_LOADING}</span>}
          {typeof files === "string" && <span className="history-note">{files}</span>}
          {Array.isArray(files) && files.length === 0 && <span className="history-note">{NO_FILES}</span>}
          {Array.isArray(files) &&
            files.map((file) => (
              <HistoryFileRow
                key={file.change.path}
                file={file}
                palette={palette}
                sha={commit.sha}
                onOpen={onOpen}
              />
            ))}
        </div>
      )}
    </div>
  );
}

export function ChangesList({
  store,
  state,
  runtime,
  environment,
  root,
  group,
  git,
  gitRead,
  palette,
  viewed,
  session,
  sessionName,
  wide,
  onOpen,
}: {
  store: AppStore;
  state: AppState;
  runtime: RuntimeKey;
  environment: string;
  root: string | null;
  group: TerminalGroup;
  git: GroupGit | undefined;
  gitRead: boolean;
  palette: IconPaletteId;
  viewed: string | undefined;
  session: number;
  sessionName: string;
  wide: boolean;
  onOpen: (path: string, view: FileView, opening: FileOpening) => void;
}) {
  const [message, setMessage] = useState("");
  const [notice, setNotice] = useState<string>();
  const [confirm, setConfirm] = useState<FileChange>();
  const [reviewing, setReviewing] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(true);
  const [collapsedSections, setCollapsedSections] = useState<ReadonlySet<string>>(() => new Set());
  const [layout, setLayout] = useState<ChangeLayout>(() => readLayout(localStorage));
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(() => new Set());
  const [switching, setSwitching] = useState(false);
  const [creatingBranch, setCreatingBranch] = useState(false);
  const [creatingTag, setCreatingTag] = useState(false);
  const gitMenu = useMenu();
  const history = useCommitHistory(store, runtime, environment, root ?? undefined, git, state.views[runtime]?.finished ?? 0);
  const groupId = group.id;
  const permissions = store.client(runtime)?.permissions ?? [];
  const canDrive = permissions.includes("drive");

  if (!root) {
    return (
      <div className="empty files-empty">
        <Icon name="git-branch" />
        <strong>{NO_REPOSITORY_TITLE}</strong>
        <span className="detail">{NO_REPOSITORY_TEXT}</span>
      </div>
    );
  }
  if (!git && !gitRead) {
    return (
      <div className="empty files-empty" role="status">
        <Icon name="git-branch" />
        <span className="detail">{CHANGES_LOADING}</span>
      </div>
    );
  }
  if (!git) {
    return (
      <div className="empty files-empty">
        <Icon name="git-branch" />
        <strong>{NO_REPOSITORY_TITLE}</strong>
        <span className="detail">{NO_REPOSITORY_TEXT}</span>
      </div>
    );
  }

  const sections = changeSections(git);
  const caption = branchCaption(git);
  const branches = git.refs.branches;
  const graph = commitGraph(history.commits);

  function stage(change: FileChange, staged: boolean) {
    sendCommand(store, runtime, staged ? unstageChangesCommand(environment, groupId, [change.path]) : stageChangesCommand(environment, groupId, [change.path]));
  }

  async function askDiscard(change: FileChange) {
    const title = change.kind === "untracked" ? DELETE_FILE_TITLE : DISCARD_FILE_TITLE;
    const detail = change.kind === "untracked" ? DELETE_FILE_DETAIL : DISCARD_FILE_DETAIL;
    const confirmed = await confirmDialog({
      title,
      detail,
      confirmLabel: change.kind === "untracked" ? "Delete" : "Discard",
      tone: "destructive",
    });
    if (confirmed) {
      sendCommand(store, runtime, discardChangeCommand(environment, groupId, change));
    }
  }

  async function askDiscardFolder(folder: FolderNode) {
    const count = folderFiles(folder).length;
    const detail = count === 1 ? DISCARD_FOLDER_ONE : `${count} ${DISCARD_FOLDER_MANY}`;
    const confirmed = await confirmDialog({
      title: DISCARD_FOLDER_TITLE,
      detail,
      confirmLabel: "Discard",
      tone: "destructive",
    });
    if (confirmed) {
      sendCommand(store, runtime, discardFolderCommand(environment, groupId, folder.path));
    }
  }

  function pickLayout(next: ChangeLayout) {
    writeLayout(localStorage, next);
    setLayout(next);
  }

  function toggleFolder(key: string) {
    setExpanded((previous) => {
      const next = new Set(previous);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  }

  function submitCommit(push: boolean, amend: boolean) {
    const command = commitCommand(environment, groupId, message, amend ? "amend" : "new", push);
    if (!command) {
      setNotice(MESSAGE_REQUIRED);
      return;
    }
    void store
      .send(runtime, command)
      .then((reply) => {
        if (reply.outcome === "refused") {
          warn(reply.message);
          return;
        }
        setMessage("");
        setNotice(push ? COMMITTED_PUSHED : COMMITTED);
      })
      .catch(warn);
  }

  return (
    <div className="changes-body">
      <div className="changes-toolbar">
        <button className="changes-branch" title={BRANCH_TITLE} onClick={() => setSwitching(true)}>
          <Icon name="git-branch" size="sm" />
          <span>{caption}</span>
        </button>
        <span className="changes-toolbar-end">
          <button
            className="round"
            title={layout === "tree" ? VIEW_AS_LIST : VIEW_AS_TREE}
            aria-label={layout === "tree" ? VIEW_AS_LIST : VIEW_AS_TREE}
            onClick={() => pickLayout(layout === "tree" ? "list" : "tree")}
          >
            <Icon name={layout === "tree" ? "list-view" : "tree-view"} size="sm" />
          </button>
          {layout === "tree" && (
            <button
              className="round"
              title={COLLAPSE_ALL}
              aria-label={COLLAPSE_ALL}
              onClick={() => setExpanded(collapseFolders)}
            >
              <Icon name="collapse-all" size="sm" />
            </button>
          )}
          <button className="round" title={REVIEW_TITLE} aria-label={REVIEW_TITLE} onClick={() => setReviewing(true)}>
            <Icon name="task-done-01" size="sm" />
          </button>
          <button
            className="round"
            title={REFRESH_TITLE}
            aria-label={REFRESH_TITLE}
            onClick={() => sendCommand(store, runtime, refreshGitCommand(environment, groupId))}
          >
            <Icon name="refresh" size="sm" />
          </button>
          <MenuTrigger title={MORE_TITLE} onClick={gitMenu.show} icon="more-horizontal" />
        </span>
      </div>

      <CommitBox
        message={message}
        notice={notice}
        canDrive={canDrive}
        onMessage={(next) => {
          setMessage(next);
          setNotice(undefined);
        }}
        onCommit={submitCommit}
        wide={wide}
      />

      <div className="change-list">
        {sections.length === 0 && (
          <div className="empty files-empty change-empty">
            <strong>{NO_CHANGES_TITLE}</strong>
            <span className="detail">{NO_CHANGES_TEXT}</span>
          </div>
        )}
        {sections.map((section) => {
          const staged = section.label === "Staged Changes";
          const changeRow = (change: FileChange, depth = 0) => (
            <ChangeRow
              key={`${section.label}/${change.path}`}
              path={change.path}
              change={change}
              lines={git.lines[change.path]}
              palette={palette}
              selected={viewed === change.path}
              staged={staged}
              canDrive={canDrive}
              onOpen={onOpen}
              onStage={() => stage(change, staged)}
              onDiscard={() => askDiscard(change)}
              onMenu={() => setConfirm(change)}
              depth={depth}
            />
          );
          return (
            <section key={section.label} className="change-section">
              <SectionHeader
                label={section.label.toUpperCase()}
                count={section.changes.length}
                stage={!staged}
                canDrive={canDrive}
                collapsed={collapsedSections.has(section.label)}
                onToggle={() =>
                  setCollapsedSections((previous) => {
                    const next = new Set(previous);
                    if (next.has(section.label)) next.delete(section.label);
                    else next.add(section.label);
                    return next;
                  })
                }
                onStageAll={() =>
                  sendCommand(store, runtime, staged ? unstageAllCommand(environment, groupId) : stageAllCommand(environment, groupId))
                }
              />
              {!collapsedSections.has(section.label) &&
                (layout === "list"
                  ? section.changes.map((change) => changeRow(change))
                  : treeRows(changeTree(section.changes), expanded).map(({ node, depth }) =>
                      node.kind === "folder" ? (
                        <FolderRow
                          key={node.key}
                          folder={node}
                          depth={depth}
                          expanded={expanded.has(node.key)}
                          canDrive={canDrive}
                          onToggle={() => toggleFolder(node.key)}
                          onDiscard={() => askDiscardFolder(node)}
                        />
                      ) : (
                        changeRow(node.change, depth)
                      ),
                    ))}
            </section>
          );
        })}
      </div>

      <section className="history">
        <div className="history-head">
          <button className="history-toggle" onClick={() => setHistoryOpen((open) => !open)}>
            <span className={historyOpen ? "history-chevron open" : "history-chevron"}>
              <Icon name="arrow-down-01" size="xs" />
            </span>
            <span>{HISTORY_TITLE}</span>
          </button>
          <button className="round" title={HISTORY_RELOAD} aria-label={HISTORY_RELOAD} onClick={history.refresh}>
            <Icon name="refresh" size="xs" />
          </button>
        </div>
        {historyOpen && (
        <div className="history-list">
          {history.loading && <span className="history-note">{HISTORY_LOADING}</span>}
          {history.error && <span className="history-note">{history.error}</span>}
          {!history.loading && !history.error && history.commits.length === 0 && (
            <span className="history-note">{HISTORY_EMPTY}</span>
          )}
          {history.commits.map((commit, index) => (
            <HistoryCommitRow
              key={commit.sha}
              commit={commit}
              files={history.files[commit.sha]}
              expanded={history.expanded.has(commit.sha)}
              palette={palette}
              wide={wide}
              graph={graph[index]}
              onToggle={() => history.toggle(commit.sha)}
              onOpen={onOpen}
            />
          ))}
        </div>
        )}
      </section>

      {switching && (
        <BranchSwitcher
          branches={branches}
          worktrees={git.worktrees}
          onClose={() => setSwitching(false)}
          onCheckOut={(branch) => {
            sendCommand(store, runtime, checkOutCommand(environment, groupId, branch));
            setSwitching(false);
          }}
          onWorktree={(branch) => {
            sendCommand(store, runtime, openBranchWorktreeCommand(environment, groupId, branch));
            setSwitching(false);
          }}
          onCreateWorktree={(name) => {
            sendCommand(store, runtime, createWorktreeCommand(environment, groupId, name));
            setSwitching(false);
          }}
        />
      )}

      {creatingBranch && (
        <NameDialog
          title={NEW_BRANCH}
          onClose={() => setCreatingBranch(false)}
          onCreate={(name) => {
            sendCommand(store, runtime, createBranchCommand(environment, groupId, name));
            setCreatingBranch(false);
          }}
        />
      )}

      {creatingTag && (
        <NameDialog
          title={NEW_TAG}
          onClose={() => setCreatingTag(false)}
          onCreate={(name) => {
            sendCommand(store, runtime, createTagCommand(environment, groupId, name));
            setCreatingTag(false);
          }}
        />
      )}

      {gitMenu.open && (
        <MenuSurface title={MORE_TITLE} wide={wide} onClose={gitMenu.close} className="git-menu">
          {(close) => {
            const run = (command: Parameters<typeof sendCommand>[2]) => {
              sendCommand(store, runtime, command);
              close();
            };
            return (
              <>
                <MenuItem label="Pull" disabled={!canDrive} onPick={() => run(pullCommand(environment, groupId))} />
                <MenuItem label="Push" disabled={!canDrive} onPick={() => run(pushCommand(environment, groupId))} />
                <MenuItem label="Fetch" disabled={!canDrive} onPick={() => run(fetchCommand(environment, groupId))} />
                <MenuItem label="Pull, Push" disabled={!canDrive} onPick={() => run(syncCommand(environment, groupId))} />
                <MenuItem label={CHECKOUT_TO} disabled={!canDrive} onPick={() => { close(); setSwitching(true); }} />
                <MenuItem label={CREATE_BRANCH} disabled={!canDrive} onPick={() => { close(); setCreatingBranch(true); }} />
                <MenuItem
                  label={STAGE_ALL}
                  disabled={!canDrive}
                  onPick={() => run(stageAllCommand(environment, groupId))}
                />
                <MenuItem
                  label={UNSTAGE_ALL}
                  disabled={!canDrive}
                  onPick={() => run(unstageAllCommand(environment, groupId))}
                />
                <MenuItem label="Stash" disabled={!canDrive} onPick={() => run(stashCommand(environment, groupId))} />
                <MenuItem label="Pop stash" disabled={!canDrive} onPick={() => run(popStashCommand(environment, groupId))} />
                <MenuSeparator />
                <div className="menu-caption">{TAGS}</div>
                <MenuItem label={CREATE_TAG} disabled={!canDrive} onPick={() => { close(); setCreatingTag(true); }} />
                <MenuItem label={PUSH_TAGS} disabled={!canDrive} onPick={() => run(pushTagsCommand(environment, groupId))} />
                {git.refs.tags.length > 0 && <div className="menu-caption">{DELETE_TAG}</div>}
                {git.refs.tags.map((tag) => (
                  <MenuItem
                    key={tag}
                    label={tag}
                    danger
                    disabled={!canDrive}
                    onPick={() => run(deleteTagCommand(environment, groupId, tag))}
                  />
                ))}
              </>
            );
          }}
        </MenuSurface>
      )}

      {confirm && (
        <MenuSurface title={changeMenuLabel(confirm)} wide={wide} onClose={() => setConfirm(undefined)} className="git-menu">
          {(close) => (
            <>
              <MenuItem
                label={OPEN_CHANGES}
                onPick={() => {
                  onOpen(confirm.path, "changes", "preview");
                  close();
                }}
              />
              <MenuItem
                label={COPY_PATH}
                onPick={() => {
                  void navigator.clipboard?.writeText(confirm.path);
                  close();
                }}
              />
              <MenuItem
                label={changeMenuLabel(confirm)}
                danger
                disabled={!canDrive}
                onPick={() => {
                  askDiscard(confirm);
                  close();
                }}
              />
            </>
          )}
        </MenuSurface>
      )}

      {reviewing && (
        <SessionChangesSheet
          store={store}
          state={state}
          runtime={runtime}
          environment={environment}
          session={session}
          name={sessionName}
          wide={wide}
          onClose={() => setReviewing(false)}
        />
      )}
    </div>
  );
}
