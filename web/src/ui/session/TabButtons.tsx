import type { TerminalNode } from "../../protocol/TerminalNode";
import { type FileTab } from "../../state/fileTabs";
import { type TabKey } from "../../state/panes";
import { baseName } from "../files/treeRows";
import { Icon } from "../primitives/Icon";
import { useLongPress } from "../primitives/longPress";
import { MenuTrigger } from "../primitives/Menu";
import { CLOSE_TAB } from "./tabLabels";
import { badgeLook, stateDot, tabMarks } from "./tabLook";

const FILE_ICON = "file-01";
const SHORT_SHA_LENGTH = 8;

export type StripTab = { key: TabKey; node: TerminalNode } | { key: TabKey; tab: FileTab };

export function fileTabTitle(tab: FileTab): string {
  const name = baseName(tab.path);
  if (tab.view === "changes") return `${name} (changes)`;
  if (typeof tab.view === "object") return `${name} (${tab.view.commit.slice(0, SHORT_SHA_LENGTH)})`;
  return name;
}

export function FileTabButton({
  tab,
  active,
  wide,
  onShow,
  onPin,
  onMenu,
  onClose,
}: {
  tab: FileTab;
  active: boolean;
  wide: boolean;
  onShow: () => void;
  onPin: () => void;
  onMenu: () => void;
  onClose: () => void;
}) {
  const longPress = useLongPress(onMenu);
  const name = fileTabTitle(tab);
  return (
    <>
      <button
        className={active ? "tab active" : "tab"}
        title={tab.path}
        onClick={() => {
          if (!longPress.consume()) onShow();
        }}
        onDoubleClick={() => {
          if (!tab.pinned) onPin();
        }}
        onContextMenu={(event) => {
          event.preventDefault();
          onMenu();
        }}
        {...longPress.handlers}
      >
        <span className="tab-badge bare">
          <Icon name={FILE_ICON} size="sm" />
        </span>
        <span className={tab.pinned ? "tab-title" : "tab-title preview"}>{name}</span>
      </button>
      {wide ? (
        <button className="tab-close" title={CLOSE_TAB} aria-label={CLOSE_TAB} onClick={onClose}>
          <Icon name="cancel-01" size="xs" />
        </button>
      ) : (
        <MenuTrigger title={`${name} actions`} onClick={onMenu} className="tab-more" />
      )}
    </>
  );
}

export function NodeTabButton({
  node,
  active,
  wide,
  onShow,
  onPin,
  onMenu,
  onClose,
}: {
  node: TerminalNode;
  active: boolean;
  wide: boolean;
  onShow: () => void;
  onPin: () => void;
  onMenu: () => void;
  onClose: () => void;
}) {
  const longPress = useLongPress(onMenu);
  const badge = badgeLook(node);
  const preview = node.file ? !node.file.pinned : false;
  const dot = stateDot(node.state);
  return (
    <>
      <button
        className={active ? "tab active" : "tab"}
        onClick={() => {
          if (!longPress.consume()) onShow();
        }}
        onDoubleClick={() => {
          if (preview) onPin();
        }}
        onContextMenu={(event) => {
          event.preventDefault();
          onMenu();
        }}
        {...longPress.handlers}
      >
        <span className={`tab-badge ${badge.fill}`}>
          <Icon name={badge.icon} size="xs" />
          {dot && <span className={`tab-dot ${dot}`} />}
        </span>
        <span className={preview ? "tab-title preview" : "tab-title"}>{node.title}</span>
        {tabMarks(node).map((mark) => (
          <Icon key={mark} name={mark} size="xs" tone="muted" />
        ))}
      </button>
      {wide ? (
        <button className="tab-close" title={CLOSE_TAB} aria-label={CLOSE_TAB} onClick={onClose}>
          <Icon name="cancel-01" size="xs" />
        </button>
      ) : (
        <MenuTrigger title={`${node.title} actions`} onClick={onMenu} className="tab-more" />
      )}
    </>
  );
}
