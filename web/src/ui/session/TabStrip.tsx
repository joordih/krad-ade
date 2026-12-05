import { useState, type DragEvent } from "react";
import { MAX_PANES, type PaneAxis, type TabKey } from "../../state/panes";
import { Icon } from "../primitives/Icon";
import { MenuTrigger } from "../primitives/Menu";
import { RenameField, useRename } from "../primitives/RenameField";
import { FileTabButton, NodeTabButton, type StripTab } from "./TabButtons";
import { ADD_TAB, CLOSE_PANE, FILES_LABEL, SPLIT_DOWN, SPLIT_RIGHT } from "./tabLabels";
import { TabMenu } from "./TabMenu";

const TAB_DRAG_MIME = "application/x-krad-tab";

export type { StripTab } from "./TabButtons";

export function TabStrip({
  tabs,
  activeKey,
  paneId,
  paneCount,
  focused,
  wide,
  global,
  filesShown,
  filesHint,
  onBack,
  onFiles,
  onShow,
  onAdd,
  onRename,
  onClose,
  onPin,
  onSplit,
  onClosePane,
  onMove,
  onMoveOther,
  onNudge,
}: {
  tabs: readonly StripTab[];
  activeKey: TabKey | undefined;
  paneId: string;
  paneCount: number;
  focused: boolean;
  wide: boolean;
  global: boolean;
  filesShown: boolean;
  filesHint: string;
  onBack: () => void;
  onFiles: () => void;
  onShow: (key: TabKey) => void;
  onAdd: () => void;
  onRename: (id: number, title: string) => void;
  onClose: (key: TabKey) => void;
  onPin: (key: TabKey) => void;
  onSplit: (axis: PaneAxis, key?: TabKey) => void;
  onClosePane: (paneId: string) => void;
  onMove: (key: TabKey, index: number) => void;
  onMoveOther: (key: TabKey) => void;
  onNudge: (key: TabKey, delta: number) => void;
}) {
  const [menuTab, setMenuTab] = useState<StripTab>();
  const [renamed, setRenamed] = useState<number>();
  const [dragged, setDragged] = useState<TabKey>();
  const [drop, setDrop] = useState<number>();
  const canSplit = paneCount < MAX_PANES;
  const rename = useRename((draft) => {
    if (renamed !== undefined) onRename(renamed, draft);
  });

  function startDrag(event: DragEvent<HTMLDivElement>, key: TabKey) {
    event.dataTransfer.setData(TAB_DRAG_MIME, key);
    event.dataTransfer.effectAllowed = "move";
    setDragged(key);
    setMenuTab(undefined);
  }

  function endDrag() {
    setDragged(undefined);
    setDrop(undefined);
  }

  function indexAt(container: HTMLElement, clientX: number): number {
    const elements = Array.from(container.querySelectorAll<HTMLElement>("[data-tab-key]"));
    const found = elements.findIndex((element) => {
      const rect = element.getBoundingClientRect();
      return clientX < rect.left + rect.width / 2;
    });
    return found < 0 ? elements.length : found;
  }

  function dragOver(event: DragEvent<HTMLDivElement>) {
    if (!event.dataTransfer.types.includes(TAB_DRAG_MIME)) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "move";
    setDrop(indexAt(event.currentTarget, event.clientX));
  }

  function dragLeave(event: DragEvent<HTMLDivElement>) {
    if (event.currentTarget.contains(event.relatedTarget as Node | null)) return;
    setDrop(undefined);
  }

  function dropTab(event: DragEvent<HTMLDivElement>) {
    const key = event.dataTransfer.getData(TAB_DRAG_MIME) || dragged;
    event.preventDefault();
    const index = indexAt(event.currentTarget, event.clientX);
    endDrag();
    if (key) onMove(key, index);
  }

  function wrapClass(key: TabKey, index: number): string {
    const classes = ["tab-wrap"];
    if (key === activeKey) classes.push("active");
    if (key === dragged) classes.push("dragging");
    if (drop === index) classes.push("drop-before");
    else if (drop === tabs.length && index === tabs.length - 1) classes.push("drop-after");
    return classes.join(" ");
  }

  return (
    <>
      <div
        className={focused && paneCount > 1 ? "tabs focused" : "tabs"}
        data-pane-strip={paneId}
        onDragOver={dragOver}
        onDragLeave={dragLeave}
        onDrop={dropTab}
      >
        {global && (
          <button className="round back" onClick={onBack} title="Sessions">
            <Icon name="arrow-left-01" size="sm" />
          </button>
        )}
        {tabs.map((tab, index) => (
          <div
            key={tab.key}
            data-tab-key={tab.key}
            className={wrapClass(tab.key, index)}
            draggable={wide && !rename.renaming}
            onDragStart={(event) => startDrag(event, tab.key)}
            onDragEnd={endDrag}
          >
            {"node" in tab ? (
              rename.renaming && renamed === tab.node.id ? (
                <div className="tab renaming">
                  <RenameField rename={rename} label="Tab name" className="tab-rename-input" />
                </div>
              ) : (
                <NodeTabButton
                  node={tab.node}
                  active={tab.key === activeKey}
                  wide={wide}
                  onShow={() => onShow(tab.key)}
                  onPin={() => onPin(tab.key)}
                  onMenu={() => setMenuTab(tab)}
                  onClose={() => onClose(tab.key)}
                />
              )
            ) : (
              <FileTabButton
                tab={tab.tab}
                active={tab.key === activeKey}
                wide={wide}
                onShow={() => onShow(tab.key)}
                onPin={() => onPin(tab.key)}
                onMenu={() => setMenuTab(tab)}
                onClose={() => onClose(tab.key)}
              />
            )}
          </div>
        ))}
        <MenuTrigger title={ADD_TAB} onClick={onAdd} className="tab-add" icon="add-01" />
        {paneCount > 1 && (
          <span className="tab-actions">
            {canSplit && (
              <>
                <MenuTrigger title={SPLIT_RIGHT} icon="layout-2-column" onClick={() => onSplit("horizontal")} className="tab-action" />
                <MenuTrigger title={SPLIT_DOWN} icon="layout-2-row" onClick={() => onSplit("vertical")} className="tab-action" />
              </>
            )}
            <MenuTrigger title={CLOSE_PANE} icon="cancel-01" onClick={() => onClosePane(paneId)} className="tab-action" />
          </span>
        )}
        {global && (
          <button
            className={filesShown ? "round files-toggle on" : "round files-toggle"}
            title={wide ? `${FILES_LABEL} (${filesHint})` : FILES_LABEL}
            aria-label={FILES_LABEL}
            aria-pressed={filesShown}
            onClick={onFiles}
          >
            <Icon name="sidebar-right" size="sm" />
          </button>
        )}
      </div>
      {menuTab && (
        <TabMenu
          menu={menuTab}
          tabs={tabs}
          paneCount={paneCount}
          wide={wide}
          onDismiss={() => setMenuTab(undefined)}
          onPin={onPin}
          onRename={(id, title) => {
            setRenamed(id);
            rename.start(title);
          }}
          onSplit={onSplit}
          onMoveOther={onMoveOther}
          onNudge={onNudge}
          onClose={onClose}
        />
      )}
    </>
  );
}
