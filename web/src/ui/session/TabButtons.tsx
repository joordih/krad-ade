import type { TerminalNode } from "../../protocol/TerminalNode";
import { type FileTab } from "../../state/fileTabs";
import { type TabKey } from "../../state/panes";
import { baseName } from "../files/treeRows";
import { Glyph } from "../primitives/Glyph";
import { Icon } from "../primitives/Icon";
import { useLongPress } from "../primitives/longPress";
import { MenuTrigger } from "../primitives/Menu";
import { CLOSE_TAB } from "./tabLabels";
import { stateDot, tabGlyph } from "./tabLook";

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
        <Glyph name="file" />
        <span className={tab.pinned ? "tab-title" : "tab-title preview"}>{name}</span>
      </button>
      {wide ? (
        <button className="tab-close" title={CLOSE_TAB} aria-label={CLOSE_TAB} onClick={onClose}>
          <Glyph name="close" />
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
  const preview = node.file ? !node.file.pinned : false;
  const dot = stateDot(node.state);
  return (
    <>
      <button
        className={active ? "tab active" : "tab"}
        title={node.title}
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
        <Glyph name={tabGlyph(node.kind ?? "Terminal")} />
        <span className={preview ? "tab-title preview" : "tab-title"}>{node.title}</span>
        {node.cloud && <Icon name="cloud" size="xs" tone="muted" />}
        {dot && <span className={`notice-dot ${dot}`} />}
      </button>
      {wide ? (
        <button className="tab-close" title={CLOSE_TAB} aria-label={CLOSE_TAB} onClick={onClose}>
          <Glyph name="close" />
        </button>
      ) : (
        <MenuTrigger title={`${node.title} actions`} onClick={onMenu} className="tab-more" />
      )}
    </>
  );
}
