import { useEffect, useRef, useState } from "react";
import type { FileOpening } from "../../protocol/FileOpening";
import type { FileView } from "../../protocol/FileView";
import { runtimeFileNode, shownFileTab } from "../../state/fileTabs";
import type { ProblemJump } from "../../state/problems";
import { placedSession, sessionNodes, shownNode, type SessionPlace } from "../../state/sessions";
import type { AppState, AppStore } from "../../state/store";
import { FilesPanel } from "../files/FilesPanel";
import type { FilesPanel as FilesPanelState } from "../files/useFilesPanel";
import { useFileTabs } from "../files/useFileTabs";
import { sendCommand } from "../primitives/send";
import { SubagentsPanel } from "../workers/SubagentsPanel";
import { useSubagentsPanel } from "../workers/useSubagentsPanel";
import { Home } from "./Home";
import type { SessionLinks } from "./SessionHeader";
import { SessionView } from "./SessionView";

export type QuickOpenRequest = {
  path: string;
  opening: FileOpening;
  nonce: number;
  onDone: () => void;
};

export function SessionArea({
  store,
  state,
  selected,
  picked,
  onPick,
  onBack,
  wide,
  quickOpen,
  files,
  tabSlot,
  links,
  onSearch,
  onSettings,
  home,
}: {
  store: AppStore;
  state: AppState;
  selected: SessionPlace | undefined;
  picked: number | undefined;
  onPick: (terminal: number | undefined) => void;
  onBack: () => void;
  wide: boolean;
  quickOpen?: QuickOpenRequest;
  files: FilesPanelState;
  tabSlot: HTMLElement | null;
  links: SessionLinks;
  onSearch: () => void;
  onSettings: () => void;
  home: string | undefined;
}) {
  const fileTabs = useFileTabs(selected);
  const found = placedSession(state, selected);
  const connected = state.status.status === "open";
  const runtime = selected?.runtime;
  const environment = found?.environment;
  const group = environment?.groups.find((known) => known.id === found?.session.group);
  const nodes = environment && found ? sessionNodes(environment, found.session) : [];
  const active = found ? shownNode(nodes, found.session, picked) : undefined;
  const viewed = shownFileTab(fileTabs)?.path ?? active?.file?.path;
  const [jump, setJump] = useState<ProblemJump | undefined>(undefined);
  const jumps = useRef(0);
  const seen = useRef({ key: fileTabs.key, picked });
  const subagents = useSubagentsPanel({
    view: runtime ? state.views[runtime] : undefined,
    runtime,
    chat: environment && active?.kind === "Chat" ? { environment: environment.name, terminal: active.id } : undefined,
    offers: wide && !files.shown,
  });
  const lead = subagents.lead;
  const leadShown =
    runtime !== undefined &&
    lead?.runtime === runtime &&
    lead.chat.environment === environment?.name &&
    nodes.some((node) => node.id === lead.chat.terminal);

  function toggleFiles() {
    if (!leadShown) {
      files.toggle();
      return;
    }
    subagents.close();
    if (!files.shown) files.toggle();
  }

  useEffect(() => {
    const last = seen.current;
    seen.current = { key: fileTabs.key, picked };
    if (last.key === fileTabs.key && last.picked !== picked) fileTabs.hide();
  });

  function open(path: string, view: FileView, opening: FileOpening) {
    const node = view === "edit" ? runtimeFileNode(nodes, path) : undefined;
    if (node && runtime && environment) {
      fileTabs.hide();
      onPick(node.id);
      if (opening === "pinned" && !node.file?.pinned) {
        sendCommand(store, runtime, {
          area: "node",
          environment: environment.name,
          edit: { verb: "pin_file", terminal: node.id },
        });
      }
    } else {
      fileTabs.open(path, view, opening);
    }
    if (!wide) files.close();
  }

  function jumpTo(path: string, line: number) {
    jumps.current += 1;
    open(path, "edit", "pinned");
    setJump({ path, line, nonce: jumps.current });
  }

  useEffect(() => {
    if (!quickOpen) return;
    open(quickOpen.path, "edit", quickOpen.opening);
    quickOpen.onDone();
  }, [quickOpen]);

  return (
    <>
      <main className="main session-main">
        {selected ? (
          <SessionView
            store={store}
            state={state}
            selected={selected}
            picked={picked}
            onPick={onPick}
            onBack={onBack}
            wide={wide}
            fileTabs={fileTabs}
            filesShown={files.shown && !leadShown}
            filesHint={files.hint}
            tabSlot={tabSlot}
            links={links}
            onFiles={toggleFiles}
            subagents={subagents}
            jump={jump}
            onJump={jumpTo}
          />
        ) : (
          <Home environment={home} onNewSession={links.onNewSession} onSearch={onSearch} onSettings={onSettings} />
        )}
      </main>
      {leadShown && (
        <SubagentsPanel
          key={`${runtime}/${lead.chat.environment}/${lead.chat.terminal}`}
          store={store}
          state={state}
          runtime={runtime}
          lead={lead.chat}
          wide={wide}
          onPick={onPick}
          onClose={subagents.close}
        />
      )}
      {files.shown && !leadShown && runtime && environment && (
        <FilesPanel
          key={`${runtime}/${environment.name}/${group?.root ?? ""}`}
          store={store}
          state={state}
          runtime={runtime}
          environment={environment.name}
          host={environment.host}
          group={group}
          connected={connected}
          viewed={viewed}
          wide={wide}
          session={found.session.id}
          sessionName={found.session.name}
          onOpen={open}
          onJump={jumpTo}
          onClose={files.close}
        />
      )}
    </>
  );
}
