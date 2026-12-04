import { useEffect, useRef } from "react";
import type { AgentPreset } from "../../protocol/AgentPreset";
import type { TerminalNode } from "../../protocol/TerminalNode";
import { fileTabId, type FileTab } from "../../state/fileTabs";
import {
  closeNodeCommands,
  newChatCommands,
  newTerminalCommands,
  renameNodeCommand,
} from "../../state/commands/sessions";
import { defaultChatHarness, harnessLabel } from "../../state/harnesses";
import { newResumeId } from "../../state/ids";
import { NEW_CHAT_EVENT, SPLIT_PANE_EVENT } from "../../state/keymap";
import { fileIdOf, fileTabKey, nodeIdOf, nodeTabKey, type Pane, type TabKey } from "../../state/panes";
import { jumpFor, type ProblemJump } from "../../state/problems";
import { placedSession, sessionNodes, type SessionPlace } from "../../state/sessions";
import {
  STOP_CANCEL,
  STOP_CONFIRM,
  STOP_TITLE,
  leadEnding,
  leadTerminal,
  workersOf,
} from "../../state/workers";
import { confirmDialog } from "../../state/dialogs";
import type { AppState, AppStore } from "../../state/store";
import { ChatView } from "../chat/ChatView";
import { FileTabBody } from "../files/FileTabBody";
import type { FileTabsOf } from "../files/useFileTabs";
import { Icon } from "../primitives/Icon";
import { useMenu } from "../primitives/Menu";
import { sendCommand, sendCommands } from "../primitives/send";
import { TerminalView } from "../terminal/TerminalView";
import { NewTabMenu } from "./NewTabMenu";
import { PaneTree } from "./PaneSplit";
import { TabStrip, type StripTab } from "./TabStrip";
import { usePanes } from "./usePanes";

const NOOP = () => undefined;

export function SessionView({
  store,
  state,
  selected,
  picked,
  onPick,
  onBack,
  wide,
  fileTabs,
  filesShown,
  filesHint,
  onFiles,
  jump,
  onJump,
}: {
  store: AppStore;
  state: AppState;
  selected: SessionPlace | undefined;
  picked: number | undefined;
  onPick: (terminal: number | undefined) => void;
  onBack: () => void;
  wide: boolean;
  fileTabs: FileTabsOf;
  filesShown: boolean;
  filesHint: string;
  onFiles: () => void;
  jump: ProblemJump | undefined;
  onJump: (path: string, line: number) => void;
}) {
  const add = useMenu();
  const found = placedSession(state, selected);
  const nodes = found ? sessionNodes(found.environment, found.session) : [];
  const keys: TabKey[] = [...nodes.map((node) => nodeTabKey(node.id)), ...fileTabs.tabs.map((tab) => fileTabKey(fileTabId(tab)))];
  const panes = usePanes(found ? selected : undefined, keys);
  const shownPick = useRef<number | undefined>(undefined);
  const newChatShortcut = useRef<() => void>(NOOP);
  const splitPaneShortcut = useRef<() => void>(NOOP);

  useEffect(() => {
    const onNewChat = () => newChatShortcut.current();
    const onSplitPane = () => splitPaneShortcut.current();
    addEventListener(NEW_CHAT_EVENT, onNewChat);
    addEventListener(SPLIT_PANE_EVENT, onSplitPane);
    return () => {
      removeEventListener(NEW_CHAT_EVENT, onNewChat);
      removeEventListener(SPLIT_PANE_EVENT, onSplitPane);
    };
  }, []);

  useEffect(() => {
    if (picked === undefined) {
      shownPick.current = undefined;
      return;
    }
    if (shownPick.current === picked) return;
    const tabKey = nodeTabKey(picked);
    if (!panes.panes.some((pane) => pane.tabs.includes(tabKey))) return;
    shownPick.current = picked;
    panes.show(tabKey);
  }, [picked, panes]);

  useEffect(() => {
    if (fileTabs.shown) panes.show(fileTabKey(fileTabs.shown));
  }, [fileTabs.shown, panes.show]);

  if (!selected || !found) {
    newChatShortcut.current = NOOP;
    splitPaneShortcut.current = NOOP;
    return <div className="empty">{selected ? "Opening this session…" : "Pick a session."}</div>;
  }
  const { environment, session } = found;
  const { runtime } = selected;
  const name = environment.name;
  const settings = state.views[runtime]?.snapshot?.settings;
  const group = environment.groups.find((known) => known.id === session.group);
  const root = group?.root ?? null;
  const key = `${runtime}/${name}`;
  const firstPane = panes.panes[0]?.id;

  function openTab(commands: ReturnType<typeof newChatCommands>, id: number) {
    if (environment.active_session !== session.id) {
      sendCommand(store, runtime, { area: "session", environment: name, edit: { verb: "select", session: session.id } });
    }
    sendCommands(store, runtime, commands);
    pick(id);
  }

  function newChat() {
    const id = environment.next_id;
    openTab(newChatCommands(name, id, session.group, defaultChatHarness(settings), newResumeId), id);
  }

  function newTerminal(preset: AgentPreset) {
    const id = environment.next_id;
    openTab(newTerminalCommands(name, id, session.group, preset, harnessLabel(settings, preset), root), id);
  }

  function pick(id: number) {
    fileTabs.hide();
    onPick(id);
  }

  async function closeTab(id: number) {
    if (leadTerminal(session) === id) {
      const ending = leadEnding(environment, session, "close_tab");
      if (ending.working) {
        const confirmed = await confirmDialog({
          title: STOP_TITLE,
          detail: ending.warning ?? undefined,
          confirmLabel: STOP_CONFIRM,
          cancelLabel: STOP_CANCEL,
          tone: "destructive",
        });
        if (!confirmed) return;
      }
      for (const worker of workersOf(session)) {
        if (worker.session != null) sendCommands(store, runtime, closeNodeCommands(name, worker.terminal));
      }
    }
    sendCommands(store, runtime, closeNodeCommands(name, id));
    if (picked === id) onPick(undefined);
  }

  function closeFile(id: string) {
    fileTabs.close(id);
  }

  function closeKey(tabKey: TabKey) {
    const nodeId = nodeIdOf(tabKey);
    if (nodeId !== undefined) {
      closeTab(nodeId);
      return;
    }
    const fileId = fileIdOf(tabKey);
    if (fileId !== undefined) closeFile(fileId);
  }

  function pinKey(tabKey: TabKey) {
    const nodeId = nodeIdOf(tabKey);
    if (nodeId !== undefined) {
      sendCommand(store, runtime, { area: "node", environment: name, edit: { verb: "pin_file", terminal: nodeId } });
      return;
    }
    const fileId = fileIdOf(tabKey);
    if (fileId !== undefined) fileTabs.pin(fileId);
  }

  function showKey(tabKey: TabKey) {
    panes.show(tabKey);
    const nodeId = nodeIdOf(tabKey);
    if (nodeId !== undefined) {
      pick(nodeId);
      return;
    }
    const fileId = fileIdOf(tabKey);
    if (fileId !== undefined) fileTabs.show(fileId);
  }

  function dropTab(paneId: string, tabKey: TabKey, index: number) {
    const pane = panes.panes.find((known) => known.id === paneId);
    if (!pane) return;
    const from = pane.tabs.indexOf(tabKey);
    if (from < 0) {
      panes.move(tabKey, paneId, index);
      return;
    }
    const to = from < index ? index - 1 : index;
    panes.reorder(paneId, from, to);
  }

  function split(axis: "horizontal" | "vertical", tabKey?: TabKey) {
    panes.split(axis, tabKey);
  }

  function stripTabs(pane: Pane): StripTab[] {
    const list: StripTab[] = [];
    for (const tabKey of pane.tabs) {
      const nodeId = nodeIdOf(tabKey);
      if (nodeId !== undefined) {
        const node = nodes.find((known) => known.id === nodeId);
        if (node) {
          list.push({ key: tabKey, node });
          continue;
        }
      }
      const fileId = fileIdOf(tabKey);
      if (fileId !== undefined) {
        const tab = fileTabs.tabs.find((known) => fileTabId(known) === fileId);
        if (tab) list.push({ key: tabKey, tab });
      }
    }
    return list;
  }

  function fileBody(tab: FileTab) {
    return (
      <FileTabBody
        store={store}
        state={state}
        runtime={runtime}
        environment={name}
        host={environment.host}
        root={root}
        path={tab.path}
        view={tab.view}
        wide={wide}
        group={group?.id}
        jump={jumpFor(jump, tab.path)}
      />
    );
  }

  function nodeBody(node: TerminalNode) {
    if (node.file) {
      return (
        <FileTabBody
          store={store}
          state={state}
          runtime={runtime}
          environment={name}
          host={environment.host}
          root={root}
          path={node.file.path}
          view={node.file.view ?? "edit"}
          wide={wide}
          group={group?.id}
          jump={jumpFor(jump, node.file.path)}
        />
      );
    }
    const ref = { environment: name, terminal: node.id };
    if (node.kind === "Chat") {
      return <ChatView key={`${key}/${node.id}`} store={store} state={state} runtime={runtime} chat={ref} node={node} root={root} wide={wide} onPick={pick} />;
    }
    return (
      <TerminalView
        key={`${key}/${node.id}`}
        store={store}
        runtime={runtime}
        terminal={ref}
        wide={wide}
        root={root}
        onOpenPath={onJump}
      />
    );
  }

  function renderBody(tabKey: TabKey) {
    const nodeId = nodeIdOf(tabKey);
    if (nodeId !== undefined) {
      const node = nodes.find((known) => known.id === nodeId);
      return node ? nodeBody(node) : <div className="empty">This tab is not available.</div>;
    }
    const fileId = fileIdOf(tabKey);
    const tab = fileId === undefined ? undefined : fileTabs.tabs.find((known) => fileTabId(known) === fileId);
    return tab ? fileBody(tab) : <div className="empty">This file is not open.</div>;
  }

  function emptyPane(pane: Pane) {
    return (
      <div className="pane-empty">
        <Icon name="layout-2-column" size="sm" tone="muted" />
        <span className="pane-empty-title">Empty pane</span>
        <span className="pane-empty-hint">Drag a tab here.</span>
        {panes.panes.length > 1 && (
          <button className="button pane-empty-close" onClick={() => panes.close(pane.id)}>
            Close pane
          </button>
        )}
      </div>
    );
  }

  function renderPane(pane: Pane, global: boolean) {
    const tabs = stripTabs(pane);
    const activeKey = pane.active ?? tabs[0]?.key;
    return (
      <>
        <TabStrip
          tabs={tabs}
          activeKey={activeKey}
          paneId={pane.id}
          paneCount={panes.panes.length}
          focused={panes.focused === pane.id}
          wide={wide}
          global={global}
          filesShown={filesShown}
          filesHint={filesHint}
          onBack={onBack}
          onFiles={onFiles}
          onShow={showKey}
          onAdd={() => {
            panes.focus(pane.id);
            add.show();
          }}
          onRename={(id, title) => sendCommand(store, runtime, renameNodeCommand(name, id, title))}
          onClose={closeKey}
          onPin={pinKey}
          onSplit={split}
          onClosePane={panes.close}
          onMove={(tabKey, index) => dropTab(pane.id, tabKey, index)}
          onMoveOther={panes.moveOther}
          onNudge={panes.nudge}
        />
        <div className="pane-body">{activeKey === undefined ? emptyPane(pane) : renderBody(activeKey)}</div>
      </>
    );
  }

  function paneTitle(pane: Pane): string {
    const activeKey = pane.active ?? pane.tabs[0];
    if (activeKey === undefined) return "Empty pane";
    const nodeId = nodeIdOf(activeKey);
    if (nodeId !== undefined) {
      const node = nodes.find((known) => known.id === nodeId);
      if (node) return node.title;
    }
    const fileId = fileIdOf(activeKey);
    const tab = fileId === undefined ? undefined : fileTabs.tabs.find((known) => fileTabId(known) === fileId);
    return tab ? tab.path.split("/").at(-1) ?? tab.path : "Empty pane";
  }

  function mobile() {
    const focused = panes.panes.find((pane) => pane.id === panes.focused) ?? panes.panes[0];
    if (!focused) return null;
    return (
      <>
        {panes.panes.length > 1 && (
          <div className="pane-switcher">
            <button className="round back" onClick={onBack} title="Sessions">
              <Icon name="arrow-left-01" size="sm" />
            </button>
            <div className="pane-switch-list">
              {panes.panes.map((pane) => (
                <button
                  key={pane.id}
                  className={pane.id === panes.focused ? "pane-switch on" : "pane-switch"}
                  onClick={() => panes.focus(pane.id)}
                >
                  {paneTitle(pane)}
                </button>
              ))}
            </div>
            <button
              className={filesShown ? "round files-toggle on" : "round files-toggle"}
              title={filesHint}
              aria-label="Files"
              aria-pressed={filesShown}
              onClick={onFiles}
            >
              <Icon name="sidebar-right" size="sm" />
            </button>
          </div>
        )}
        <div className="pane-card mobile-pane">{renderPane(focused, panes.panes.length === 1)}</div>
      </>
    );
  }

  newChatShortcut.current = newChat;
  splitPaneShortcut.current = () => split("horizontal");

  return (
    <>
      {wide ? (
        <div className="pane-tree">
          <PaneTree
            node={panes.root}
            arrangement={panes}
            renderPane={(pane) => renderPane(pane, pane.id === firstPane)}
            onFocus={panes.focus}
            onResize={panes.resize}
          />
        </div>
      ) : (
        mobile()
      )}
      {add.open && <NewTabMenu settings={settings} wide={wide} onClose={add.close} onChat={newChat} onTerminal={newTerminal} />}
    </>
  );
}
