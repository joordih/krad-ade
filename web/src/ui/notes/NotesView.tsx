import { useMemo, useState } from "react";
import {
  DEFAULT_FOLDER_NAME,
  DEFAULT_NOTE_TITLE,
  NO_NOTE_TABS,
  buildVaultTree,
  expandedTo,
  noteName,
  noteTarget,
  openNoteTab,
  pinNoteTab,
  type NoteTab,
  type VaultEntryKind,
} from "../../state/notes";
import { NOTE_GRAPH_HOPS, graphAround, layoutGraph, noteGraph } from "../../state/noteGraph";
import { noteAttachmentPath } from "../../state/noteMedia";
import { movablePaths } from "../../state/noteMove";
import { groupsOf } from "../../state/sessions";
import { LOCAL, type AppState, type AppStore } from "../../state/store";
import { pushToast } from "../../state/toasts";
import { useWide } from "../shell/useWide";
import { NoteAttachmentPreview } from "./NoteAttachmentPreview";
import { NoteEditor, type NoteMode } from "./NoteEditor";
import { NoteGraph, type NoteGraphMode } from "./NoteGraph";
import { NoteInspector } from "./NoteInspector";
import { NotesEmpty } from "./NotesEmpty";
import { NotesHeader, type NotesPanel } from "./NotesHeader";
import { NotesTabs } from "./NotesTabs";
import { VaultTree } from "./VaultTree";
import { createFolderFile, createNoteFile, deleteFile, moveFile, renameFile, uploadFile } from "./notesFiles";
import { useNoteDrafts } from "./useNoteDrafts";
import { useNotesVault } from "./useNotesVault";

const NO_GROUP_TITLE = "No group selected";
const NO_GROUP_TEXT = "Notes live in a group's repository, in docs/notes. Pick a group in the sidebar.";
const NO_NOTE_TITLE = "No note open";
const NO_NOTE_TEXT = "Pick one in the sidebar, or find it from the command palette.";
const NEW_NOTE = "New note";
const BACK = "Back to sessions";
const HEADING_DELAY = 60;
const VAULT_ERROR = "The vault could not be read.";

type Panel = NotesPanel;

export function NotesView({
  store,
  state,
  environment,
  group,
  onClose,
}: {
  store: AppStore;
  state: AppState;
  environment: string;
  group: number | undefined;
  onClose: () => void;
}) {
  const chosen = useMemo(
    () => groupsOf(state, environment).find((item) => item.group?.id === group)?.group,
    [state, environment, group],
  );
  const root = chosen?.root;
  const { vault, refresh } = useNotesVault(store, environment, root);
  const canDrive = store.client(LOCAL)?.permissions?.includes("drive") ?? false;
  const wide = useWide();
  const [mode, setMode] = useState<NoteMode>("reading");
  const shownMode: NoteMode = wide || mode !== "split" ? mode : "reading";
  const [selected, setSelected] = useState<string>();
  const [selectedKind, setSelectedKind] = useState<VaultEntryKind>();
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(() => new Set());
  const [tabs, setTabs] = useState<readonly NoteTab[]>(NO_NOTE_TABS);
  const [active, setActive] = useState<string>();
  const [graphOpen, setGraphOpen] = useState(false);
  const [graphMode, setGraphMode] = useState<NoteGraphMode>("vault");
  const [graphDepth, setGraphDepth] = useState(NOTE_GRAPH_HOPS);
  const [attachment, setAttachment] = useState<string>();
  const [tagFilter, setTagFilter] = useState<string>();
  const [query, setQuery] = useState("");
  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [panel, setPanel] = useState<Panel>("note");
  const { drafts, dirty, saving, errors, setDrafts, save: saveDraft, change, forget } = useNoteDrafts(
    store,
    environment,
    root,
    canDrive,
    refresh,
  );

  const texts = useMemo(() => {
    const map: Record<string, string> = {};
    for (const note of vault.notes) map[note.path] = note.text;
    return map;
  }, [vault.notes]);
  const tree = useMemo(() => buildVaultTree(vault.entries), [vault.entries]);
  const graph = useMemo(() => {
    if (!graphOpen) return undefined;
    const whole = noteGraph(vault.index);
    const wanted = graphMode === "local" ? (active ? graphAround(whole, active, graphDepth) : { nodes: [], edges: [] }) : whole;
    return layoutGraph(wanted);
  }, [active, graphDepth, graphMode, graphOpen, vault.index]);
  const activeNote = active ? vault.index.byPath[active] : undefined;
  const activeText = active ? (drafts[active] ?? texts[active] ?? "") : "";

  function complain(error: unknown) {
    pushToast({ level: "error", text: error instanceof Error ? error.message : VAULT_ERROR });
  }

  function reveal(path: string) {
    setSelected(path);
    setSelectedKind("note");
    setExpanded((previous) => expandedTo(previous, path));
    setTabs((previous) => openNoteTab(previous, path));
    setActive(path);
    setGraphOpen(false);
    setPanel("note");
    setDrafts((previous) => {
      if (previous[path] !== undefined) return previous;
      const text = texts[path];
      return text === undefined ? previous : { ...previous, [path]: text };
    });
  }

  function openNote(path: string) {
    if (vault.index.byPath[path]) reveal(path);
  }

  function select(path: string, kind: VaultEntryKind) {
    setSelected(path);
    setSelectedKind(kind);
  }

  function toggle(path: string) {
    setExpanded((previous) => {
      const next = new Set(previous);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  }

  function discard(paths: readonly string[]) {
    const matches = (candidate: string) => paths.some((path) => candidate === path || candidate.startsWith(`${path}/`));
    const remaining = tabs.filter((tab) => !matches(tab.path));
    setTabs(remaining);
    if (active && matches(active)) setActive(remaining[remaining.length - 1]?.path);
    forget(paths);
  }

  function close(path: string) {
    const value = drafts[path];
    if (dirty.has(path) && value !== undefined && canDrive) void saveDraft(path, value);
    discard([path]);
  }

  function activate(path: string) {
    setActive(path);
    setSelected(path);
    setSelectedKind("note");
    setGraphOpen(false);
    setPanel("note");
  }

  async function createNote(folder: string) {
    if (!canDrive || !root) return;
    try {
      const name = await createNoteFile(store, environment, root, folder, DEFAULT_NOTE_TITLE);
      if (!name) return;
      setDrafts((previous) => ({ ...previous, [name]: previous[name] ?? `# ${noteName(name)}\n\n` }));
      reveal(name);
      refresh();
    } catch (error) {
      complain(error);
    }
  }

  async function createFolder(folder: string) {
    if (!canDrive || !root) return;
    try {
      const name = await createFolderFile(store, environment, root, folder, DEFAULT_FOLDER_NAME);
      if (!name) return;
      setExpanded((previous) => new Set(previous).add(name));
      refresh();
    } catch (error) {
      complain(error);
    }
  }

  async function rename(path: string, name: string) {
    if (!canDrive || !root) return;
    try {
      await renameFile(store, environment, root, path, name);
      discard([path]);
      refresh();
    } catch (error) {
      complain(error);
    }
  }

  async function move(paths: readonly string[], into: string) {
    if (!canDrive || !root) return;
    const moving = movablePaths(paths, into);
    if (moving.length === 0) return;
    try {
      for (const path of moving) await moveFile(store, environment, root, path, into);
      if (selected && moving.includes(selected)) {
        setSelected(undefined);
        setSelectedKind(undefined);
      }
      discard(moving);
      refresh();
    } catch (error) {
      complain(error);
    }
  }

  async function remove(path: string) {
    if (!canDrive || !root || !window.confirm(`Delete "${path}"?`)) return;
    try {
      await deleteFile(store, environment, root, path);
      discard([path]);
      refresh();
    } catch (error) {
      complain(error);
    }
  }

  async function upload(file: File): Promise<string | undefined> {
    if (!canDrive || !root) return undefined;
    try {
      const name = await uploadFile(store, environment, root, file);
      if (name) refresh();
      return name;
    } catch (error) {
      complain(error);
      return undefined;
    }
  }

  function jumpTo(line: number) {
    if (shownMode === "source") setMode("reading");
    window.setTimeout(() => {
      document.getElementById(`notes-h-${line}`)?.scrollIntoView({ block: "start", behavior: "smooth" });
    }, HEADING_DELAY);
  }

  function follow(target: string, heading: string | undefined, markdown = false) {
    if (!active) return;
    if (markdown) {
      const attachmentPath = noteAttachmentPath(active, target);
      if (attachmentPath) {
        setAttachment(attachmentPath);
        return;
      }
    }
    const found = noteTarget(vault.index, active, target, heading, markdown ? "markdown" : "wiki");
    if (!found) return;
    if ("path" in found) {
      openNote(found.path);
      if (found.headingLine !== undefined) jumpTo(found.headingLine);
      return;
    }
    if (!canDrive || !root) return;
    void createNoteFile(store, environment, root, "", found.title)
      .then((name) => {
        if (!name) return;
        setDrafts((previous) => ({ ...previous, [name]: previous[name] ?? `# ${found.title}\n\n` }));
        reveal(name);
        refresh();
      })
      .catch(complain);
  }

  function showGraph() {
    setGraphOpen(true);
    setPanel("note");
  }

  function showInspector() {
    if (wide) {
      setInspectorOpen((open) => !open);
      return;
    }
    if (inspectorOpen && panel === "inspector") {
      setPanel("note");
      return;
    }
    setInspectorOpen(true);
    setPanel("inspector");
  }

  if (!chosen) {
    return (
      <main className="main notes-main">
        <NotesEmpty title={NO_GROUP_TITLE} text={NO_GROUP_TEXT} action={BACK} onAction={onClose} wide />
      </main>
    );
  }

  return (
    <main className="main notes-main">
      <div className={`notes panel-${panel}${inspectorOpen ? "" : " no-inspector"}`}>
        <NotesHeader
          groupName={chosen.name}
          panel={panel}
          onPanel={(next) => {
            if (next === "inspector") setInspectorOpen(true);
            setPanel(next);
          }}
          onClose={onClose}
        />
        <div className="notes-body">
          <aside className="notes-vault-pane">
            <VaultTree
              index={vault.index}
              tree={tree}
              expanded={expanded}
              selected={selected}
              selectedKind={selectedKind}
              active={active}
              tagFilter={tagFilter}
              query={query}
              canDrive={canDrive}
              onQuery={setQuery}
              onToggle={toggle}
              onSelect={select}
              onOpen={openNote}
              onAttachment={setAttachment}
              onMove={move}
              onTagFilter={setTagFilter}
              onNewNote={(folder) => void createNote(folder)}
              onNewFolder={(folder) => void createFolder(folder)}
              onRename={(path, name) => void rename(path, name)}
              onDelete={(path) => void remove(path)}
              onCollapseAll={() => setExpanded(new Set())}
              onRefresh={refresh}
              onGraph={showGraph}
            />
          </aside>
          <section className="notes-surface">
            <NotesTabs
              tabs={tabs}
              active={active}
              graphOpen={graphOpen}
              inspectorOpen={inspectorOpen}
              dirty={dirty}
              saving={saving}
              canDrive={canDrive}
              mode={shownMode}
              onActivate={activate}
              onClose={close}
              onPin={(path) => setTabs((previous) => pinNoteTab(previous, path))}
              onMode={setMode}
              onGraph={() => setGraphOpen((open) => !open)}
              onInspector={showInspector}
              onSave={() => active && void saveDraft(active, activeText)}
            />
            {vault.error && <p className="notes-error">{vault.error}</p>}
            {graphOpen && graph ? (
              <NoteGraph
                layout={graph}
                active={active}
                mode={graphMode}
                depth={graphDepth}
                onMode={setGraphMode}
                onDepth={setGraphDepth}
                onOpen={openNote}
              />
            ) : active ? (
              <>
                {errors[active] && <p className="notes-error">{errors[active]}</p>}
                <NoteEditor
                  path={active}
                  text={activeText}
                  mode={shownMode}
                  canDrive={canDrive}
                  onChange={(value) => change(active, value)}
                  onWiki={follow}
                  onUpload={upload}
                  onAttachment={setAttachment}
                  onSave={() => void saveDraft(active, activeText)}
                />
              </>
            ) : (
              <NotesEmpty
                title={NO_NOTE_TITLE}
                text={NO_NOTE_TEXT}
                action={canDrive ? NEW_NOTE : undefined}
                onAction={() => void createNote("")}
              />
            )}
          </section>
          {inspectorOpen && (
            <aside className="notes-inspector-pane">
              <NoteInspector
                note={activeNote}
                index={vault.index}
                tagFilter={tagFilter}
                onOpen={openNote}
                onHeading={jumpTo}
                onTag={setTagFilter}
              />
            </aside>
          )}
        </div>
      </div>
      {attachment && root && (
        <NoteAttachmentPreview
          store={store}
          environment={environment}
          root={root}
          path={attachment}
          onClose={() => setAttachment(undefined)}
        />
      )}
    </main>
  );
}
