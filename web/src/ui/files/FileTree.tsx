import { pathKey } from "../../state/paths";
import { useState, type DragEvent, type KeyboardEvent } from "react";
import { diagnosticsOf, listingOf } from "../../state/files";
import { changeMark, changeTone, type ChangeMarks } from "../../state/git";
import type { RuntimeView } from "../../state/runtimeView";
import { pasteDestination, type FileClipboard } from "./clipboard";
import { FileTreeRow, FILE_DRAG_TYPE, type FileRowActions } from "./FileTreeRow";
import { FilesHeader } from "./FilesHeader";
import type { IconPaletteId } from "./fileIcons";
import { problemSeverity } from "./problems";
import {
  clickSelection,
  EMPTY_SELECTION,
  selectAll,
  type FileSelection,
  type SelectMode,
} from "./selection";
import { treeRows } from "./treeRows";

export function FileTree({
  view,
  environment,
  root,
  groupRoot,
  wide,
  expanded,
  selected,
  selection,
  clipboard,
  palette,
  marks,
  actions,
  onBrowse,
  onSearch,
  onCollapseAll,
  onRefresh,
  onSelectionChange,
}: {
  view: RuntimeView | undefined;
  environment: string;
  root: string;
  groupRoot: string;
  wide: boolean;
  expanded: ReadonlySet<string>;
  selected: string | undefined;
  selection: FileSelection;
  clipboard: FileClipboard | undefined;
  palette: IconPaletteId;
  marks: ChangeMarks;
  actions: FileRowActions;
  onBrowse: (path: string) => void;
  onSearch: () => void;
  onCollapseAll: () => void;
  onRefresh: () => void;
  onSelectionChange: (selection: FileSelection) => void;
}) {
  const [over, setOver] = useState(false);
  const rows = treeRows(root, (dir) => (view ? listingOf(view.folders, environment, dir) : undefined), expanded);
  const listing = view ? listingOf(view.folders, environment, root) : undefined;
  const visible = rows.map((row) => row.entry);

  function rootDrag(event: DragEvent<HTMLDivElement>) {
    if (!actions.canDrive) return;
    const types = Array.from(event.dataTransfer.types);
    if (!types.includes(FILE_DRAG_TYPE) && !types.includes("Files")) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = types.includes(FILE_DRAG_TYPE) ? "move" : "copy";
    setOver(true);
  }

  function rootDrop(event: DragEvent<HTMLDivElement>) {
    if (!actions.canDrive) return;
    const internal = Array.from(event.dataTransfer.types).includes(FILE_DRAG_TYPE);
    const source = internal ? event.dataTransfer.getData(FILE_DRAG_TYPE) || event.dataTransfer.getData("text/plain") : "";
    const files = Array.from(event.dataTransfer.files);
    if (source === "" && files.length === 0) return;
    event.preventDefault();
    setOver(false);
    if (source !== "") actions.onMoveInto(source, root);
    else actions.onUpload(root, files);
  }

  function select(entry: (typeof visible)[number], mode: SelectMode) {
    onSelectionChange(clickSelection(selection, entry, mode, visible));
  }

  function shortcut(event: KeyboardEvent<HTMLDivElement>) {
    if ((event.metaKey || event.ctrlKey) && !event.altKey) {
      if (event.code === "KeyA") {
        event.preventDefault();
        onSelectionChange(selectAll(visible));
        return;
      }
      if (event.code === "KeyC" && actions.canDrive && selection.entries.length > 0) {
        event.preventDefault();
        actions.onCopy(selection.entries);
        return;
      }
      if (event.code === "KeyX" && actions.canDrive && selection.entries.length > 0) {
        event.preventDefault();
        actions.onCut(selection.entries);
        return;
      }
      if (event.code === "KeyV" && actions.canDrive && clipboard) {
        event.preventDefault();
        actions.onPaste(pasteDestination(selection.entries, root));
        return;
      }
    }
    if ((event.code === "Delete" || event.code === "Backspace") && actions.canDrive && selection.entries.length > 0) {
      event.preventDefault();
      actions.onDeleteMany(selection.entries);
      return;
    }
    if (event.code === "Escape" && selection.entries.length > 0) {
      event.preventDefault();
      onSelectionChange(EMPTY_SELECTION);
    }
  }

  return (
    <div
      className={over ? "files-tree drop-target" : "files-tree"}
      onDragOver={rootDrag}
      onDragLeave={() => setOver(false)}
      onDrop={rootDrop}
      onKeyDown={shortcut}
    >
      <FilesHeader
        root={root}
        groupRoot={groupRoot}
        canDrive={actions.canDrive}
        onBrowse={onBrowse}
        onSearch={onSearch}
        onRefresh={onRefresh}
        onCollapseAll={onCollapseAll}
        onNewFile={() => actions.onCreateFile(root)}
        onNewFolder={() => actions.onCreateFolder(root)}
        onUpload={(files) => actions.onUpload(root, files)}
      />
      <div className="files-tree-scroll">
        {rows.map((row) => {
          const directory = row.entry.kind === "directory";
          const problem = view
            ? problemSeverity(diagnosticsOf(view.diagnostics, environment, row.entry.path))
            : undefined;
          const change = marks.files.get(pathKey(row.entry.path));
          return (
            <FileTreeRow
              key={`${row.entry.path}/${row.label ?? ""}`}
              row={row}
              selected={row.entry.path === selected}
              wide={wide}
              palette={palette}
              problem={problem}
              mark={change ? { text: changeMark(change), tone: changeTone(change) } : undefined}
              folderChanged={directory && marks.folders.has(pathKey(row.entry.path))}
              selection={selection.entries}
              clipboard={clipboard}
              cut={clipboard?.mode === "cut" && clipboard.entries.some((entry) => entry.path === row.entry.path)}
              onSelect={select}
              actions={actions}
            />
          );
        })}
        {listing !== undefined && listing.length === 0 && <p className="sidebar-empty">This folder is empty.</p>}
        {listing === undefined && <p className="sidebar-empty">Opening this folder…</p>}
      </div>
    </div>
  );
}
