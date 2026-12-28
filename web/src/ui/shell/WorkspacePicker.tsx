import { Glyph } from "../primitives/Glyph";
import { MenuItem, MenuSurface, useMenu } from "../primitives/Menu";
import type { WorkspaceEntry } from "./workspaces";

const SWITCH_WORKSPACE = "Switch workspace";

export function WorkspacePicker({
  entries,
  current,
  wide,
  onPick,
}: {
  entries: readonly WorkspaceEntry[];
  current: string;
  wide: boolean;
  onPick: (name: string) => void;
}) {
  const menu = useMenu();
  const shown = entries.find((entry) => entry.name === current);
  if (!shown) return null;
  return (
    <span className="top-menu workspace">
      <button
        className="workspace-button"
        type="button"
        title={SWITCH_WORKSPACE}
        aria-label={`${SWITCH_WORKSPACE}: ${current}`}
        aria-haspopup="menu"
        aria-expanded={menu.open}
        onClick={menu.show}
      >
        <Glyph name={shown.remote ? "remote" : "local"} />
        <span className="workspace-name">{shown.name}</span>
        {shown.detail && <span className={shown.offline ? "workspace-detail offline" : "workspace-detail"}>{shown.detail}</span>}
        <Glyph name="chevron-down" size="xs" />
      </button>
      {menu.open && (
        <MenuSurface title={SWITCH_WORKSPACE} wide={wide} onClose={menu.close}>
          {(dismiss) =>
            entries.map((entry) => (
              <MenuItem
                key={entry.name}
                glyph={entry.remote ? "remote" : "local"}
                label={entry.name}
                detail={entry.detail}
                checked={entry.name === current}
                onPick={() => {
                  dismiss();
                  if (entry.name !== current) onPick(entry.name);
                }}
              />
            ))
          }
        </MenuSurface>
      )}
    </span>
  );
}
