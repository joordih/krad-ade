import { useRef, useState, type CSSProperties } from "react";
import type { VaultEntryKind } from "../../protocol/VaultEntryKind";
import { findNotes, newEntryFolder, noteName, treeRows, type VaultIndex, type VaultNode } from "../../state/notes";
import { Icon } from "../primitives/Icon";

const NEW_NOTE = "New note";
const NEW_FOLDER = "New folder";
const COLLAPSE = "Collapse all folders";
const GRAPH = "Open the graph of the vault";
const REFRESH = "Reload the vault";
const CLEAR_TAG = "Show every note";
const SEARCH = "Search notes";
const EMPTY = "No notes in this vault yet.";
const NO_MATCHES = "No notes match that search.";
const NO_TAG_MATCHES = "No notes carry that tag.";
const MORE = "Note actions";

export function VaultTree({
  index,
  tree,
  expanded,
  selected,
  selectedKind,
  active,
  tagFilter,
  query,
  canDrive,
  onQuery,
  onToggle,
  onSelect,
  onOpen,
  onTagFilter,
  onNewNote,
  onNewFolder,
  onRename,
  onDelete,
  onCollapseAll,
  onRefresh,
  onGraph,
}: {
  index: VaultIndex;
  tree: readonly VaultNode[];
  expanded: ReadonlySet<string>;
  selected: string | undefined;
  selectedKind: VaultEntryKind | undefined;
  active: string | undefined;
  tagFilter: string | undefined;
  query: string;
  canDrive: boolean;
  onQuery: (query: string) => void;
  onToggle: (path: string) => void;
  onSelect: (path: string, kind: VaultEntryKind) => void;
  onOpen: (path: string) => void;
  onTagFilter: (tag: string | undefined) => void;
  onNewNote: (folder: string) => void;
  onNewFolder: (folder: string) => void;
  onRename: (path: string, name: string) => void;
  onDelete: (path: string) => void;
  onCollapseAll: () => void;
  onRefresh: () => void;
  onGraph: () => void;
}) {
  const [menu, setMenu] = useState<string>();
  const [renaming, setRenaming] = useState<string>();
  const [draft, setDraft] = useState("");
  const cancelled = useRef(false);
  const rows = treeRows(tree, expanded, index, tagFilter);
  const results = findNotes(index, query, 20);
  const searching = query.trim() !== "";

  function startRename(path: string, name: string) {
    setMenu(undefined);
    cancelled.current = false;
    setRenaming(path);
    setDraft(name);
  }

  function commitRename() {
    if (cancelled.current) {
      cancelled.current = false;
      return;
    }
    const name = draft.trim();
    if (renaming && name !== "") onRename(renaming, name);
    setRenaming(undefined);
  }

  function cancelRename() {
    cancelled.current = true;
    setRenaming(undefined);
    setDraft("");
  }

  function pick(path: string, kind: VaultEntryKind) {
    setMenu(undefined);
    onSelect(path, kind);
    if (kind === "note") onOpen(path);
    else if (kind === "folder") onToggle(path);
  }

  function actions(node: VaultNode) {
    return (
      <div className="notes-row-menu">
        {node.kind === "folder" && (
          <>
            <button type="button" className="notes-menu-item" onClick={() => { setMenu(undefined); onSelect(node.path, node.kind); onNewNote(node.path); }}>
              {NEW_NOTE}
            </button>
            <button type="button" className="notes-menu-item" onClick={() => { setMenu(undefined); onSelect(node.path, node.kind); onNewFolder(node.path); }}>
              {NEW_FOLDER}
            </button>
          </>
        )}
        <button type="button" className="notes-menu-item" onClick={() => startRename(node.path, node.name)}>
          Rename
        </button>
        <button type="button" className="notes-menu-item danger" onClick={() => { setMenu(undefined); onDelete(node.path); }}>
          Delete
        </button>
      </div>
    );
  }

  return (
    <div className="notes-vault">
      <div className="notes-vault-tools">
        <span className="notes-label">Notes</span>
        <span className="notes-tools">
          {canDrive && (
            <>
              <button className="round notes-tool" type="button" title={NEW_NOTE} aria-label={NEW_NOTE} onClick={() => onNewNote(newEntryFolder(selected, selectedKind))}>
                <Icon name="file-add" size="sm" />
              </button>
              <button className="round notes-tool" type="button" title={NEW_FOLDER} aria-label={NEW_FOLDER} onClick={() => onNewFolder(newEntryFolder(selected, selectedKind))}>
                <Icon name="folder-add" size="sm" />
              </button>
            </>
          )}
          <button className="round notes-tool" type="button" title={COLLAPSE} aria-label={COLLAPSE} onClick={onCollapseAll}>
            <Icon name="collapse-all" size="sm" />
          </button>
          <button className="round notes-tool" type="button" title={GRAPH} aria-label={GRAPH} onClick={onGraph}>
            <Icon name="flow-connection" size="sm" />
          </button>
          <button className="round notes-tool" type="button" title={REFRESH} aria-label={REFRESH} onClick={onRefresh}>
            <Icon name="refresh" size="sm" />
          </button>
        </span>
      </div>
      <div className="notes-search">
        <Icon name="search-01" size="sm" tone="muted" />
        <input
          className="notes-search-input"
          value={query}
          placeholder={SEARCH}
          aria-label={SEARCH}
          onChange={(event) => onQuery(event.target.value)}
        />
      </div>
      {tagFilter && (
        <div className="notes-filter">
          <span className="notes-filter-tag">{`#${tagFilter}`}</span>
          <button className="notes-filter-clear" type="button" onClick={() => onTagFilter(undefined)}>
            {CLEAR_TAG}
          </button>
        </div>
      )}
      <div className="notes-tree">
        {searching
          ? results.map((note) => (
              <button
                key={note.path}
                className="notes-search-result"
                type="button"
                title={note.path}
                onClick={() => {
                  onSelect(note.path, "note");
                  onOpen(note.path);
                  onQuery("");
                }}
              >
                <Icon name="note-01" size="sm" tone="muted" />
                <span className="notes-row-name">{note.title}</span>
                <span className="notes-search-path">{note.path}</span>
              </button>
            ))
          : rows.map(({ node, depth }) => {
              const folder = node.kind === "folder";
              const classes = ["notes-row"];
              if (node.path === active || node.path === selected) classes.push("active");
              return (
                <div key={node.path} className="notes-row-wrap">
                  {renaming === node.path ? (
                    <input
                      className="notes-rename"
                      value={draft}
                      autoFocus
                      aria-label="New name"
                      style={{ "--krad-notes-depth": depth } as CSSProperties}
                      onChange={(event) => setDraft(event.target.value)}
                      onBlur={commitRename}
                      onKeyDown={(event) => {
                        if (event.key === "Enter") event.currentTarget.blur();
                        else if (event.key === "Escape") cancelRename();
                      }}
                    />
                  ) : (
                    <>
                      <button
                        className={classes.join(" ")}
                        type="button"
                        title={node.path}
                        style={{ "--krad-notes-depth": depth } as CSSProperties}
                        onClick={() => pick(node.path, node.kind)}
                        onDoubleClick={() => {
                          if (node.kind === "note") onOpen(node.path);
                        }}
                      >
                        <span className="notes-chevron">
                          {folder && <Icon name={expanded.has(node.path) ? "arrow-down-01" : "arrow-right-01"} size="xs" />}
                        </span>
                        <Icon
                          name={folder ? "folder-01" : node.kind === "note" ? "note-01" : "attachment-01"}
                          size="sm"
                          tone={node.kind === "note" ? "muted" : undefined}
                        />
                        <span className="notes-row-name">{folder ? node.name : noteName(node.path)}</span>
                      </button>
                      {canDrive && (
                        <button
                          className="round notes-row-more"
                          type="button"
                          title={MORE}
                          aria-label={MORE}
                          onClick={() => setMenu(menu === node.path ? undefined : node.path)}
                        >
                          <Icon name="more-horizontal" size="sm" />
                        </button>
                      )}
                    </>
                  )}
                  {menu === node.path && <div className="notes-row-wrap-menu">{actions(node)}</div>}
                </div>
              );
            })}
        {!searching && rows.length === 0 && <p className="notes-empty-note">{tagFilter ? NO_TAG_MATCHES : EMPTY}</p>}
        {searching && results.length === 0 && <p className="notes-empty-note">{NO_MATCHES}</p>}
      </div>
    </div>
  );
}
