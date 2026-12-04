import type { CSSProperties, DragEvent, MouseEvent } from "react";
import { useState } from "react";
import type { DirEntry } from "../../protocol/DirEntry";
import type { FileOpening } from "../../protocol/FileOpening";
import type { ChangeTone } from "../../state/git";
import { Icon } from "../primitives/Icon";
import { useLongPress } from "../primitives/longPress";
import { MenuItem, MenuSection, MenuSeparator, MenuSurface, useMenu } from "../primitives/Menu";
import type { FileClipboard } from "./clipboard";
import { FileIcon } from "./FileIcon";
import type { IconPaletteId } from "./fileIcons";
import type { SelectMode } from "./selection";
import type { TreeRow } from "./treeRows";

export const FILE_DRAG_TYPE = "application/x-krad-file-path";

const MENU_NEW_FILE = "New file";
const MENU_NEW_FOLDER = "New folder";
const MENU_CUT = "Cut";
const MENU_COPY = "Copy";
const MENU_PASTE = "Paste";
const MENU_RENAME = "Rename";
const MENU_MOVE = "Move";
const MENU_COPY_PATH = "Copy path";
const MENU_DELETE = "Delete";

export type FileRowActions = {
  canDrive: boolean;
  onOpen: (path: string, opening: FileOpening) => void;
  onToggle: (entry: DirEntry) => void;
  onRename: (entry: DirEntry) => void;
  onCreateFile: (dir: string) => void;
  onCreateFolder: (dir: string) => void;
  onCopyPath: (path: string) => void;
  onMoveInto: (source: string, target: string) => void;
  onUpload: (dir: string, files: readonly File[]) => void;
  onCut: (entries: readonly DirEntry[]) => void;
  onCopy: (entries: readonly DirEntry[]) => void;
  onPaste: (dir: string) => void;
  onDeleteMany: (entries: readonly DirEntry[]) => void;
  onMoveMany: (entries: readonly DirEntry[]) => void;
};

export function FileTreeRow({
  row,
  selected,
  wide,
  palette,
  problem,
  mark,
  folderChanged,
  selection,
  clipboard,
  cut,
  onSelect,
  actions,
}: {
  row: TreeRow;
  selected: boolean;
  wide: boolean;
  palette: IconPaletteId;
  problem: string | undefined;
  mark: { text: string; tone: ChangeTone } | undefined;
  folderChanged: boolean;
  selection: readonly DirEntry[];
  clipboard: FileClipboard | undefined;
  cut: boolean;
  onSelect: (entry: DirEntry, mode: SelectMode) => void;
  actions: FileRowActions;
}) {
  const menu = useMenu();
  const [over, setOver] = useState(false);
  const entry = row.entry;
  const directory = entry.kind === "directory";
  const picked = selection.some((candidate) => candidate.path === entry.path);
  const targets = picked && selection.length > 1 ? selection : [entry];
  const classes = ["files-row"];
  if (selected) classes.push("active");
  if (picked) classes.push("picked");
  if (cut) classes.push("cut");
  if (problem) classes.push(`problem-${problem}`);
  if (mark) classes.push(`tone-${mark.tone}`);

  const press = useLongPress(openMenu);

  function openMenu() {
    if (!picked) onSelect(entry, "only");
    menu.show();
  }

  function dragged(event: DragEvent<HTMLButtonElement>) {
    if (!actions.canDrive) return;
    event.dataTransfer.setData(FILE_DRAG_TYPE, entry.path);
    event.dataTransfer.setData("text/plain", entry.path);
    event.dataTransfer.effectAllowed = "move";
  }

  function overRow(event: DragEvent<HTMLButtonElement>) {
    if (!actions.canDrive) return;
    const types = Array.from(event.dataTransfer.types);
    const internal = types.includes(FILE_DRAG_TYPE);
    const external = types.includes("Files");
    if (!internal && !external) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = internal ? "move" : "copy";
    if (directory) setOver(true);
  }

  function dropped(event: DragEvent<HTMLButtonElement>) {
    if (!actions.canDrive) return;
    const internal = Array.from(event.dataTransfer.types).includes(FILE_DRAG_TYPE);
    const source = internal ? event.dataTransfer.getData(FILE_DRAG_TYPE) || event.dataTransfer.getData("text/plain") : "";
    const files = Array.from(event.dataTransfer.files);
    if (source === "" && files.length === 0) return;
    event.preventDefault();
    event.stopPropagation();
    setOver(false);
    if (!directory) return;
    if (source !== "") {
      actions.onMoveInto(source, entry.path);
      return;
    }
    actions.onUpload(entry.path, files);
  }

  function click(event: MouseEvent<HTMLButtonElement>) {
    const mode: SelectMode = event.metaKey || event.ctrlKey ? "toggle" : event.shiftKey ? "range" : "only";
    onSelect(entry, mode);
    if (mode !== "only") return;
    if (press.consume()) return;
    if (directory) actions.onToggle(entry);
    else actions.onOpen(entry.path, "preview");
  }

  return (
    <div className={over ? "files-row-wrap drop-target" : "files-row-wrap"}>
      <button
        className={classes.join(" ")}
        title={entry.path}
        style={{ "--krad-web-depth": row.depth } as CSSProperties}
        draggable={actions.canDrive}
        onClick={click}
        onDoubleClick={() => {
          if (!directory) actions.onOpen(entry.path, "pinned");
        }}
        onContextMenu={(event) => {
          event.preventDefault();
          openMenu();
        }}
        {...press.handlers}
        onDragStart={dragged}
        onDragOver={overRow}
        onDragLeave={() => setOver(false)}
        onDrop={dropped}
      >
        <span className="files-chevron">
          {directory && <Icon name={row.expanded ? "arrow-down-01" : "arrow-right-01"} size="sm" />}
        </span>
        <FileIcon name={entry.name} folder={directory} expanded={row.expanded} palette={palette} />
        <span className="files-name">{row.label ?? entry.name}</span>
        {mark && <span className={`change-mark tone-${mark.tone}`}>{mark.text}</span>}
        {folderChanged && <span className="files-folder-dot" />}
      </button>
      {menu.open && (
        <MenuSurface title={targets.length > 1 ? `${targets.length} selected` : entry.name} wide={wide} onClose={menu.close}>
          {(dismiss) => (
            <>
              {targets.length === 1 && directory && (
                <>
                  <MenuSection>
                    <MenuItem
                      label={MENU_NEW_FILE}
                      icon="file-add"
                      disabled={!actions.canDrive}
                      onPick={() => {
                        dismiss();
                        actions.onCreateFile(entry.path);
                      }}
                    />
                    <MenuItem
                      label={MENU_NEW_FOLDER}
                      icon="folder-add"
                      disabled={!actions.canDrive}
                      onPick={() => {
                        dismiss();
                        actions.onCreateFolder(entry.path);
                      }}
                    />
                    <MenuItem
                      label={MENU_PASTE}
                      disabled={!actions.canDrive || !clipboard}
                      onPick={() => {
                        dismiss();
                        actions.onPaste(entry.path);
                      }}
                    />
                  </MenuSection>
                  <MenuSeparator />
                </>
              )}
              <MenuSection>
                <MenuItem
                  label={MENU_CUT}
                  disabled={!actions.canDrive}
                  onPick={() => {
                    dismiss();
                    actions.onCut(targets);
                  }}
                />
                <MenuItem
                  label={MENU_COPY}
                  disabled={!actions.canDrive}
                  onPick={() => {
                    dismiss();
                    actions.onCopy(targets);
                  }}
                />
                <MenuItem
                  label={MENU_COPY_PATH}
                  icon="copy-01"
                  onPick={() => {
                    dismiss();
                    actions.onCopyPath(entry.path);
                  }}
                />
              </MenuSection>
              <MenuSeparator />
              <MenuSection>
                {targets.length === 1 && (
                  <MenuItem
                    label={MENU_RENAME}
                    icon="pencil-edit-01"
                    disabled={!actions.canDrive}
                    onPick={() => {
                      dismiss();
                      actions.onRename(entry);
                    }}
                  />
                )}
                <MenuItem
                  label={MENU_MOVE}
                  icon="drag-drop"
                  disabled={!actions.canDrive}
                  onPick={() => {
                    dismiss();
                    actions.onMoveMany(targets);
                  }}
                />
              </MenuSection>
              <MenuSeparator />
              <MenuSection>
                <MenuItem
                  label={MENU_DELETE}
                  icon="cancel-circle"
                  danger
                  disabled={!actions.canDrive}
                  onPick={() => {
                    dismiss();
                    actions.onDeleteMany(targets);
                  }}
                />
              </MenuSection>
            </>
          )}
        </MenuSurface>
      )}
    </div>
  );
}
