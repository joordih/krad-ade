import { useEffect, useRef, useState, type PointerEvent } from "react";
import type { DirEntry } from "../../protocol/DirEntry";
import type { FileOpening } from "../../protocol/FileOpening";
import type { FileView } from "../../protocol/FileView";
import type { Host } from "../../protocol/Host";
import type { TerminalGroup } from "../../protocol/TerminalGroup";
import { listedFolders, listingOf } from "../../state/files";
import { fileCounts, problemsByFile } from "../../state/problems";
import { panelStyle, readWidth, resizedWidth, writeWidth } from "../../state/panelWidth";
import { changeMarks, groupGit, hasGitRead, totalLines } from "../../state/git";
import { SIDE_PANEL_EVENT, sidePanelRequest } from "../../state/sidePanel";
import type { AppState, AppStore, RuntimeKey } from "../../state/store";
import { Icon } from "../primitives/Icon";
import { warn } from "../primitives/send";
import { ProblemsPanel } from "../problems/ProblemsPanel";
import { SearchPanel } from "../search/SearchPanel";
import { ChangesList } from "./ChangesList";
import { paletteFor } from "./fileIcons";
import type { FileRowActions } from "./FileTreeRow";
import { readSideSection, writeSideSection, type SideSection } from "./filesToggle";
import { FileTree } from "./FileTree";
import { EMPTY_SELECTION, type FileSelection } from "./selection";
import { packageLoads, toggled } from "./treeRows";
import { UploadProgressBar } from "./UploadProgressBar";
import { useFileActions } from "./useFileActions";
import { useFolderWatches } from "./useFolderWatches";
import { useSheetDark } from "./useSheetDark";

const PANEL_LABEL = "Files";
const CLOSE_LABEL = "Close";
const NO_FOLDER_TITLE = "No folder";
const NO_FOLDER_TEXT = "Select a group to browse its files.";
const ADDED_SIGN = "+";
const REMOVED_SIGN = "−";
const LOCAL_HOST: Host = { kind: "local" };

const SECTIONS: { section: SideSection; label: string; icon: string }[] = [
  { section: "explorer", label: "Explorer", icon: "file-01" },
  { section: "changes", label: "Changes", icon: "git-branch" },
  { section: "search", label: "Search", icon: "search-01" },
  { section: "problems", label: "Problems", icon: "alert-circle" },
];

export function FilesPanel({
  store,
  state,
  runtime,
  environment,
  host,
  group,
  connected,
  viewed,
  session,
  sessionName,
  wide,
  onOpen,
  onJump,
  onClose,
}: {
  store: AppStore;
  state: AppState;
  runtime: RuntimeKey;
  environment: string;
  host: Host | undefined;
  group: TerminalGroup | undefined;
  connected: boolean;
  viewed: string | undefined;
  session: number;
  sessionName: string;
  wide: boolean;
  onOpen: (path: string, view: FileView, opening: FileOpening) => void;
  onJump: (path: string, line: number) => void;
  onClose: () => void;
}) {
  const view = state.views[runtime];
  const palette = paletteFor(view?.snapshot?.settings.file_icon_colors, useSheetDark());
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(() => new Set());
  const [browsed, setBrowsed] = useState<string | undefined>(undefined);
  const [section, setSection] = useState<SideSection>(() => readSideSection(localStorage));
  const [selection, setSelection] = useState<FileSelection>(EMPTY_SELECTION);
  const [width, setWidth] = useState(() => readWidth(localStorage));
  const drag = useRef<{ startX: number; startWidth: number } | null>(null);

  function startResize(event: PointerEvent<HTMLElement>) {
    drag.current = { startX: event.clientX, startWidth: width };
    event.currentTarget.setPointerCapture(event.pointerId);
  }

  function resize(event: PointerEvent<HTMLElement>) {
    if (!drag.current) return;
    setWidth(resizedWidth(drag.current.startWidth, drag.current.startX - event.clientX));
  }

  function endResize() {
    if (!drag.current) return;
    drag.current = null;
    writeWidth(localStorage, width);
  }
  const groupRoot = group?.root ?? undefined;
  const root = browsed ?? groupRoot;
  const refresh = useFolderWatches({ store, runtime, environment, root, expanded, connected });
  const reads = view?.snapshot?.git ?? [];
  const git = groupRoot ? groupGit(reads, host ?? LOCAL_HOST, groupRoot) : undefined;
  const gitRead = groupRoot ? hasGitRead(reads, host ?? LOCAL_HOST, groupRoot) : false;
  const totals = git ? totalLines(git) : undefined;
  const changed = git?.status.changes.length ?? 0;
  const problemFiles = groupRoot ? problemsByFile(view?.diagnostics ?? {}, environment, groupRoot) : [];
  const problemTotals = fileCounts(problemFiles);
  const actions = useFileActions({
    store,
    runtime,
    environment,
    root: root ?? "",
    onOpen,
    onRefresh: refresh,
    onExpand: expand,
  });

  useEffect(() => {
    setSelection(EMPTY_SELECTION);
  }, [root]);

  useEffect(() => {
    if (!root || section !== "explorer") return;
    const folders = view?.folders ?? {};
    const dirs = listedFolders(folders, environment).filter((dir) => dir === root || dir.startsWith(`${root}/`));
    const needed = packageLoads(dirs, (dir) => listingOf(folders, environment, dir));
    for (const dir of needed) void store.loadFolder(runtime, environment, dir).catch(warn);
  }, [root, section, environment, runtime, store, view?.folders]);

  function expand(path: string) {
    setExpanded((previous) => new Set(previous).add(path));
    if (!listingOf(view?.folders ?? {}, environment, path)) {
      void store.loadFolder(runtime, environment, path).catch(warn);
    }
  }

  function toggle(entry: DirEntry) {
    const opening = !expanded.has(entry.path);
    setExpanded((previous) => toggled(previous, entry.path));
    if (opening && !listingOf(view?.folders ?? {}, environment, entry.path)) {
      void store.loadFolder(runtime, environment, entry.path).catch(warn);
    }
  }

  function browse(path: string) {
    setBrowsed(path);
    setExpanded(new Set());
  }

  function removeMany(entries: readonly DirEntry[]) {
    void actions.removeMany(entries).then((done) => {
      if (done) setSelection(EMPTY_SELECTION);
    });
  }

  function moveMany(entries: readonly DirEntry[]) {
    void actions.moveMany(entries).then((done) => {
      if (done) setSelection(EMPTY_SELECTION);
    });
  }

  const rowActions: FileRowActions = {
    canDrive: actions.canDrive,
    onOpen: (path, opening) => onOpen(path, "edit", opening),
    onToggle: toggle,
    onRename: actions.rename,
    onCreateFile: actions.createFile,
    onCreateFolder: actions.createFolder,
    onCopyPath: actions.copyPath,
    onMoveInto: actions.moveInto,
    onUpload: actions.uploadFiles,
    onCut: actions.cut,
    onCopy: actions.copy,
    onPaste: (dir) => {
      void actions.paste(dir);
    },
    onDeleteMany: removeMany,
    onMoveMany: moveMany,
  };

  function pickSection(next: SideSection) {
    writeSideSection(localStorage, next);
    setSection(next);
  }

  useEffect(() => {
    const opened = (event: Event) => {
      const next = sidePanelRequest(event);
      if (next) pickSection(next);
    };
    addEventListener(SIDE_PANEL_EVENT, opened);
    return () => removeEventListener(SIDE_PANEL_EVENT, opened);
  }, []);

  function body() {
    if (!root) {
      return (
        <div className="empty files-empty">
          <Icon name="folder-01" />
          <strong>{NO_FOLDER_TITLE}</strong>
          <span className="detail">{NO_FOLDER_TEXT}</span>
        </div>
      );
    }
    if (section === "changes" && group && groupRoot) {
      return (
        <ChangesList
          store={store}
          state={state}
          runtime={runtime}
          environment={environment}
          root={groupRoot}
          group={group}
          git={git}
          gitRead={gitRead}
          palette={palette}
          viewed={viewed}
          session={session}
          sessionName={sessionName}
          wide={wide}
          onOpen={onOpen}
        />
      );
    }
    if (section === "search" && groupRoot) {
      return (
        <SearchPanel
          store={store}
          runtime={runtime}
          environment={environment}
          root={groupRoot}
          onOpen={onOpen}
        />
      );
    }
    if (section === "problems") {
      return <ProblemsPanel files={problemFiles} currentPath={viewed} palette={palette} onOpen={onJump} />;
    }
    return (
      <FileTree
        view={view}
        environment={environment}
        root={root}
        groupRoot={groupRoot ?? root}
        wide={wide}
        expanded={expanded}
        selected={viewed}
        selection={selection}
        clipboard={actions.clipboard}
        palette={palette}
        marks={changeMarks(git)}
        actions={rowActions}
        onBrowse={browse}
        onSearch={() => pickSection("search")}
        onCollapseAll={() => setExpanded(new Set())}
        onRefresh={refresh}
        onSelectionChange={setSelection}
      />
    );
  }

  const panel = (
    <aside
      className={wide ? "files-panel" : "files-panel sheet"}
      aria-label={PANEL_LABEL}
      style={wide ? panelStyle(width) : undefined}
    >
      {wide && (
        <div
          className="files-resize"
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize the files panel"
          onPointerDown={startResize}
          onPointerMove={resize}
          onPointerUp={endResize}
          onPointerCancel={endResize}
        />
      )}
      <div className="side-sections">
        <div className="side-tabs">
          {SECTIONS.map((known) => (
            <button
              key={known.section}
              className={known.section === section ? "side-section active" : "side-section"}
              aria-pressed={known.section === section}
              aria-label={known.label}
              title={known.label}
              onClick={() => pickSection(known.section)}
            >
              <Icon name={known.icon} size="sm" />
              <span className="side-section-label">{known.label}</span>
              {known.section === "changes" && changed > 0 && <span className="side-section-count">{changed}</span>}
              {known.section === "problems" && problemTotals.error > 0 && (
                <span className="side-section-count error">{problemTotals.error}</span>
              )}
              {known.section === "problems" && problemTotals.warning > 0 && (
                <span className="side-section-count warning">{problemTotals.warning}</span>
              )}
            </button>
          ))}
        </div>
        {totals && (
          <span className="side-totals">
            <span className="side-added">{`${ADDED_SIGN}${totals.added}`}</span>
            <span className="side-removed">{`${REMOVED_SIGN}${totals.removed}`}</span>
          </span>
        )}
        {!wide && (
          <button className="round side-close" title={CLOSE_LABEL} aria-label={CLOSE_LABEL} onClick={onClose}>
            <Icon name="cancel-01" size="sm" />
          </button>
        )}
      </div>
      <UploadProgressBar uploading={actions.uploading} />
      {body()}
    </aside>
  );
  if (wide) return panel;
  return (
    <>
      <button className="menu-scrim" title={CLOSE_LABEL} aria-label={CLOSE_LABEL} onClick={onClose} />
      {panel}
    </>
  );
}
