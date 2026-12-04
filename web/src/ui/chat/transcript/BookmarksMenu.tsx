import { Icon } from "../../primitives/Icon";
import { MenuItem, MenuSurface, useMenu } from "../../primitives/Menu";

const TITLE = "Bookmarks";
const EMPTY = "No bookmarks yet";
const LABEL = "Bookmarks";

export type BookmarkRow = { index: number; label: string };

export function BookmarksMenu({
  rows,
  wide,
  onJump,
}: {
  rows: readonly BookmarkRow[];
  wide: boolean;
  onJump: (index: number) => void;
}) {
  const menu = useMenu();
  if (rows.length === 0) return null;
  return (
    <div className="control">
      <button className="chat-tool" title={LABEL} aria-label={LABEL} aria-haspopup="menu" aria-expanded={menu.open} onClick={menu.show}>
        <Icon name="bookmark-02" size="sm" tone="attention" />
        <span className="chat-tool-count">{rows.length}</span>
      </button>
      {menu.open && (
        <MenuSurface title={TITLE} wide={wide} onClose={menu.close} placement="below-end">
          {(dismiss) =>
            rows.length === 0 ? (
              <div className="menu-empty">{EMPTY}</div>
            ) : (
              rows.map((row) => (
                <MenuItem
                  key={row.index}
                  label={row.label}
                  icon="bookmark-02"
                  onPick={() => {
                    onJump(row.index);
                    dismiss();
                  }}
                />
              ))
            )
          }
        </MenuSurface>
      )}
    </div>
  );
}
