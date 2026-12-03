import { useState, type DragEvent } from "react";
import { diagnosticsOf, listingOf } from "../../state/files";
import { changeMark, changeTone, type ChangeMarks } from "../../state/git";
import type { RuntimeView } from "../../state/runtimeView";
import { FileTreeRow, FILE_DRAG_TYPE, type FileRowActions } from "./FileTreeRow";
import { FilesHeader } from "./FilesHeader";
import type { IconPaletteId } from "./fileIcons";
import { problemSeverity } from "./problems";
import { treeRows } from "./treeRows";

export function FileTree({
  view,
  environment,
  root,
  groupRoot,
  wide,
  expanded,
  selected,
  palette,
  marks,
  actions,
  onBrowse,
  onSearch,
  onCollapseAll,
  onRefresh,
}: {
  view: RuntimeView | undefined;
  environment: string;
  root: string;
  groupRoot: string;
  wide: boolean;
  expanded: ReadonlySet<string>;
  selected: string | undefined;
  palette: IconPaletteId;
  marks: ChangeMarks;
  actions: FileRowActions;
  onBrowse: (path: string) => void;
  onSearch: () => void;
  onCollapseAll: () => void;
  onRefresh: () => void;
}) {
  const [over, setOver] = useState(false);
  const rows = treeRows(root, (dir) => (view ? listingOf(view.folders, environment, dir) : undefined), expanded);
  const listing = view ? listingOf(view.folders, environment, root) : undefined;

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

  return (
    <div className={over ? "files-tree drop-target" : "files-tree"} onDragOver={rootDrag} onDragLeave={() => setOver(false)} onDrop={rootDrop}>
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
          const change = marks.files.get(row.entry.path);
          return (
            <FileTreeRow
              key={`${row.entry.path}/${row.label ?? ""}`}
              row={row}
              selected={row.entry.path === selected}
              wide={wide}
              palette={palette}
              problem={problem}
              mark={change ? { text: changeMark(change), tone: changeTone(change) } : undefined}
              folderChanged={directory && marks.folders.has(row.entry.path)}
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
