import { useRef } from "react";
import { useWide } from "../shell/useWide";
import { Icon } from "../primitives/Icon";
import { MenuItem, MenuSection, MenuSeparator, MenuSurface, useMenu } from "../primitives/Menu";
import { folderLabel, parentFolders } from "../../state/paths";

const RELOAD_LABEL = "Reload the files from disk";
const COLLAPSE_LABEL = "Collapse all folders";
const SEARCH_LABEL = "Search the group's files";
const NEW_FILE_LABEL = "New file";
const NEW_FOLDER_LABEL = "New folder";
const UPLOAD_LABEL = "Upload files";
const ROOT_MENU_LABEL = "Folders";
const GROUP_FOLDER = "Group's folder";

export function FilesHeader({
  root,
  groupRoot,
  canDrive,
  onBrowse,
  onSearch,
  onRefresh,
  onCollapseAll,
  onNewFile,
  onNewFolder,
  onUpload,
}: {
  root: string;
  groupRoot: string;
  canDrive: boolean;
  onBrowse: (path: string) => void;
  onSearch: () => void;
  onRefresh: () => void;
  onCollapseAll: () => void;
  onNewFile: () => void;
  onNewFolder: () => void;
  onUpload: (files: readonly File[]) => void;
}) {
  const wide = useWide();
  const menu = useMenu();
  const upload = useRef<HTMLInputElement>(null);
  const parents = parentFolders(root);

  return (
    <div className="files-root">
      <button
        className="files-root-folder"
        title={root}
        aria-label={`${folderLabel(root)} folders`}
        aria-haspopup="menu"
        onClick={menu.show}
      >
        <Icon name="folder-01" size="sm" tone="muted" />
        <span className="files-root-name">{folderLabel(root)}</span>
        <Icon name="arrow-down-01" size="xs" tone="muted" />
      </button>
      <span className="files-tree-actions">
        <button className="round files-tree-action" title={SEARCH_LABEL} aria-label={SEARCH_LABEL} onClick={onSearch}>
          <Icon name="search-01" size="sm" />
        </button>
        {canDrive && (
          <>
            <button className="round files-tree-action" title={NEW_FILE_LABEL} aria-label={NEW_FILE_LABEL} onClick={onNewFile}>
              <Icon name="file-add" size="sm" />
            </button>
            <button className="round files-tree-action" title={NEW_FOLDER_LABEL} aria-label={NEW_FOLDER_LABEL} onClick={onNewFolder}>
              <Icon name="folder-add" size="sm" />
            </button>
            <button className="round files-tree-action" title={UPLOAD_LABEL} aria-label={UPLOAD_LABEL} onClick={() => upload.current?.click()}>
              <Icon name="arrow-up-01" size="sm" />
            </button>
          </>
        )}
        <button className="round files-tree-action" title={RELOAD_LABEL} aria-label={RELOAD_LABEL} onClick={onRefresh}>
          <Icon name="refresh" size="sm" />
        </button>
        <button className="round files-tree-action" title={COLLAPSE_LABEL} aria-label={COLLAPSE_LABEL} onClick={onCollapseAll}>
          <Icon name="collapse-all" size="sm" />
        </button>
      </span>
      <input
        ref={upload}
        className="files-upload-input"
        type="file"
        multiple
        onChange={(event) => {
          const files = Array.from(event.currentTarget.files ?? []);
          event.currentTarget.value = "";
          if (files.length > 0) onUpload(files);
        }}
      />
      {menu.open && (
        <MenuSurface title={ROOT_MENU_LABEL} wide={wide} onClose={menu.close}>
          {(dismiss) => (
            <>
              {root !== groupRoot && (
                <>
                  <MenuSection>
                    <MenuItem
                      label={GROUP_FOLDER}
                      detail={groupRoot}
                      icon="home-01"
                      onPick={() => {
                        dismiss();
                        onBrowse(groupRoot);
                      }}
                    />
                  </MenuSection>
                  <MenuSeparator />
                </>
              )}
              <MenuSection>
                {parents.map((parent) => (
                  <MenuItem
                    key={parent.path}
                    label={parent.label}
                    detail={parent.path}
                    icon="folder-01"
                    onPick={() => {
                      dismiss();
                      onBrowse(parent.path);
                    }}
                  />
                ))}
              </MenuSection>
            </>
          )}
        </MenuSurface>
      )}
    </div>
  );
}
