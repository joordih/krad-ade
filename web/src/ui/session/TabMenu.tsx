import { MAX_PANES, type PaneAxis, type TabKey } from "../../state/panes";
import { MenuItem, MenuSeparator, MenuSurface } from "../primitives/Menu";
import { fileTabTitle, type StripTab } from "./TabButtons";
import { CLOSE_TAB, MOVE_LEFT, MOVE_OTHER, MOVE_RIGHT, PIN_TAB, SPLIT_DOWN, SPLIT_RIGHT } from "./tabLabels";

function menuTitle(menu: StripTab): string {
  return "node" in menu ? menu.node.title : fileTabTitle(menu.tab);
}

function menuPreview(menu: StripTab): boolean {
  if ("tab" in menu) return !menu.tab.pinned;
  return menu.node.file ? !menu.node.file.pinned : false;
}

export function TabMenu({
  menu,
  tabs,
  paneCount,
  wide,
  onDismiss,
  onPin,
  onRename,
  onSplit,
  onMoveOther,
  onNudge,
  onClose,
}: {
  menu: StripTab;
  tabs: readonly StripTab[];
  paneCount: number;
  wide: boolean;
  onDismiss: () => void;
  onPin: (key: TabKey) => void;
  onRename: (id: number, title: string) => void;
  onSplit: (axis: PaneAxis, key: TabKey) => void;
  onMoveOther: (key: TabKey) => void;
  onNudge: (key: TabKey, delta: number) => void;
  onClose: (key: TabKey) => void;
}) {
  const index = tabs.findIndex((tab) => tab.key === menu.key);
  const canSplit = paneCount < MAX_PANES && index >= 0;

  function pickSplit(dismiss: () => void, axis: PaneAxis) {
    dismiss();
    onSplit(axis, menu.key);
  }

  return (
    <MenuSurface title={menuTitle(menu)} wide={wide} onClose={onDismiss} placement="under-tabs">
      {(dismiss) => (
        <>
          {menuPreview(menu) && (
            <MenuItem
              icon="tick-02"
              label={PIN_TAB}
              onPick={() => {
                dismiss();
                onPin(menu.key);
              }}
            />
          )}
          {"node" in menu && (
            <MenuItem
              icon="pencil-edit-01"
              label="Rename"
              onPick={() => {
                dismiss();
                onRename(menu.node.id, menu.node.title);
              }}
            />
          )}
          <MenuSeparator />
          <MenuItem icon="layout-2-column" label={SPLIT_RIGHT} disabled={!canSplit} onPick={() => pickSplit(dismiss, "horizontal")} />
          <MenuItem icon="layout-2-row" label={SPLIT_DOWN} disabled={!canSplit} onPick={() => pickSplit(dismiss, "vertical")} />
          {paneCount > 1 && (
            <MenuItem
              icon="exchange-01"
              label={MOVE_OTHER}
              onPick={() => {
                dismiss();
                onMoveOther(menu.key);
              }}
            />
          )}
          <MenuSeparator />
          <MenuItem
            icon="arrow-left-01"
            label={MOVE_LEFT}
            disabled={index <= 0}
            onPick={() => {
              dismiss();
              onNudge(menu.key, -1);
            }}
          />
          <MenuItem
            icon="arrow-right-01"
            label={MOVE_RIGHT}
            disabled={index < 0 || index >= tabs.length - 1}
            onPick={() => {
              dismiss();
              onNudge(menu.key, 1);
            }}
          />
          <MenuSeparator />
          <MenuItem
            icon="cancel-01"
            label={CLOSE_TAB}
            danger
            onPick={() => {
              dismiss();
              onClose(menu.key);
            }}
          />
        </>
      )}
    </MenuSurface>
  );
}
