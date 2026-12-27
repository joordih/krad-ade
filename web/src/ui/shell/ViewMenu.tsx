import { Fragment } from "react";
import { shortcutHint } from "../../state/keymap";
import { Glyph } from "../primitives/Glyph";
import { MenuItem, MenuSeparator, MenuSurface, useMenu } from "../primitives/Menu";
import { VIEW_ENTRIES, type ShellView } from "./shellViews";

const CHANGE_VIEW = "Change view";
const USAGE_LABEL = "Usage";

export function ViewMenu({
  view,
  mac,
  wide,
  usageShown,
  onView,
  onUsage,
}: {
  view: ShellView;
  mac: boolean;
  wide: boolean;
  usageShown: boolean;
  onView: (view: ShellView) => void;
  onUsage: () => void;
}) {
  const menu = useMenu();
  return (
    <span className="top-menu">
      <button
        className="top-button"
        type="button"
        title={CHANGE_VIEW}
        aria-label={CHANGE_VIEW}
        aria-haspopup="menu"
        aria-expanded={menu.open}
        onClick={menu.show}
      >
        <Glyph name="views" />
      </button>
      {menu.open && (
        <MenuSurface title={CHANGE_VIEW} wide={wide} onClose={menu.close} placement="below-start" className="view-menu">
          {(dismiss) => (
            <>
              {VIEW_ENTRIES.map((entry) => (
                <Fragment key={entry.view}>
                  {entry.separated && <MenuSeparator />}
                  <MenuItem
                    {...entry.mark}
                    label={entry.label}
                    hint={wide && entry.shortcut ? shortcutHint(entry.shortcut, mac) : undefined}
                    checked={entry.view === view}
                    onPick={() => {
                      dismiss();
                      onView(entry.view);
                    }}
                  />
                </Fragment>
              ))}
              <MenuItem
                glyph="usage"
                label={USAGE_LABEL}
                checked={usageShown}
                toggle
                onPick={() => {
                  dismiss();
                  onUsage();
                }}
              />
            </>
          )}
        </MenuSurface>
      )}
    </span>
  );
}
