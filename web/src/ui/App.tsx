import { useEffect, useMemo, useState } from "react";
import type { AttentionTarget } from "../protocol/AttentionTarget";
import { RuntimeClient } from "../runtime/client";
import { registerWorker } from "../runtime/push";
import { dismissAttentionCommand, seenAttentionCommand } from "../state/commands/attention";
import { selectSessionCommand } from "../state/commands/sessions";
import { ARCHIVE_NO_GROUP_TEXT } from "../state/archive";
import { listedEnvironment, nextJump, reachableSpots } from "../state/jump";
import { isMacPlatform, TOGGLE_PANEL_EVENT } from "../state/keymap";
import {
  environmentNames,
  placedSession,
  sessionNodes,
  shownNode,
  terminalSession,
  type SessionPlace,
} from "../state/sessions";
import { AppStore, LOCAL, useApp, type RuntimeKey } from "../state/store";
import { pushToast } from "../state/toasts";
import { ArchiveView } from "./archive/ArchiveView";
import { DialogHost } from "./dialogs/DialogHost";
import { CommandPalette } from "./palette/CommandPalette";
import { Pairing } from "./pairing/Pairing";
import { sendCommand, warn } from "./primitives/send";
import { ReviewView } from "./review/ReviewView";
import { SessionArea } from "./session/SessionArea";
import { pairingCodeFromHash } from "./shell/address";
import { Backdrop } from "./shell/Backdrop";
import { TopBar } from "./shell/TopBar";
import { useGlobalShortcuts } from "./shell/useGlobalShortcuts";
import { useSelected } from "./shell/useSelected";
import { useWide } from "./shell/useWide";
import { startSession } from "./sidebar/newSession";
import { Sidebar } from "./sidebar/Sidebar";
import { ToastStack } from "./toasts/ToastStack";
import { DelegationInbox } from "./workers/DelegationInbox";

const BUILD = `krad-web-${__KRAD_WEB_VERSION__}`;
const SESSIONS_LABEL = "Sessions";
const REVIEW_LABEL = "Review";
const ARCHIVE_LABEL = "Archive";
type ShellView = "sessions" | "review" | "archive";

export function App() {
  const store = useMemo(() => new AppStore(new RuntimeClient({ build: BUILD })), []);
  const state = useApp(store);
  const wide = useWide();
  const [environment, setEnvironment] = useState<string>();
  const [selected, setSelected] = useSelected();
  const [picked, setPicked] = useState<number>();
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [collapsed, setCollapsed] = useState(false);
  const [view, setView] = useState<ShellView>("sessions");
  const [archiveGroup, setArchiveGroup] = useState<number>();

  useEffect(() => {
    registerWorker((url) => {
      location.hash = new URL(url).hash;
    }).catch(warn);
  }, []);

  useEffect(() => {
    store.start();
    return () => store.stop();
  }, [store]);

  const spots = useMemo(() => reachableSpots(state), [state]);

  const found = useMemo(() => placedSession(state, selected), [selected, state]);

  const shown = useMemo(
    () => found && shownNode(sessionNodes(found.environment, found.session), found.session, picked),
    [found, picked],
  );

  const mac = useMemo(() => isMacPlatform(navigator.platform), []);
  const names = environmentNames(state);
  const fromSelection = selected?.runtime === LOCAL ? selected.environment : undefined;
  const current = environment && names.includes(environment) ? environment : (fromSelection ?? names[0]);
  const toastLifetime = state.views[LOCAL]?.snapshot?.settings.toasts?.lifetime;
  const status = state.status;
  const linked = pairingCodeFromHash(location.hash);
  const paired = state.views[LOCAL]?.snapshot !== undefined;

  useGlobalShortcuts({
    enabled: paired,
    mac,
    paletteOpen,
    onPalette: () => setPaletteOpen((open) => !open),
    onDismiss: () => setPaletteOpen(false),
    onJump: jump,
    onNewSession: newSession,
    onSidebar: () => {
      if (wide) setCollapsed((value) => !value);
      else showSessions();
    },
  });

  if (status.status === "refused" || linked !== undefined || !paired) {
    return (
      <>
        <Backdrop />
        <Pairing status={status} />
        <ToastStack lifetime={toastLifetime} />
      </>
    );
  }

  function open(next: SessionPlace | undefined, terminal?: number) {
    setPicked(terminal);
    if (next) sendCommand(store, next.runtime, selectSessionCommand(next.environment, next.session));
    setSelected(next);
    setView("sessions");
  }

  function markSeen(runtime: RuntimeKey, target: AttentionTarget) {
    sendCommand(store, runtime, seenAttentionCommand(target));
  }

  function openTarget(runtime: RuntimeKey, target: AttentionTarget) {
    const session = terminalSession(state, runtime, target.environment, target.terminal);
    if (!session) {
      warn("That agent is no longer open");
      return;
    }
    setEnvironment(listedEnvironment(state, runtime, target.environment));
    open({ runtime, environment: target.environment, session: session.id }, target.terminal);
  }

  function jump() {
    const here = selected && shown ? { runtime: selected.runtime, environment: selected.environment, terminal: shown.id } : undefined;
    const next = nextJump(state, spots, here);
    if (!next) return;
    if (next.kind === "dismiss") {
      sendCommand(store, next.spot.runtime, dismissAttentionCommand(next.spot.target));
      return;
    }
    setEnvironment(next.listedIn);
    open(next.place, next.spot.target.terminal);
    markSeen(next.spot.runtime, next.spot.target);
  }

  function newSession() {
    if (!current) return;
    const group = selected?.runtime === LOCAL && found?.environment.name === current ? (found.session.group ?? null) : null;
    startSession(store, state, current, group, open);
  }

  function togglePanel() {
    dispatchEvent(new Event(TOGGLE_PANEL_EVENT));
  }

  function showSessions() {
    if (!wide) open(undefined);
  }

  function toggleReview() {
    setView((shown) => (shown === "review" ? "sessions" : "review"));
  }

  const foundHere = found && found.environment.name === current && selected?.runtime === LOCAL ? found : undefined;

  function openArchive(group?: number) {
    const target = group ?? foundHere?.session.group ?? undefined;
    if (target === undefined) {
      pushToast({ level: "warning", text: ARCHIVE_NO_GROUP_TEXT });
      return;
    }
    setArchiveGroup(target);
    setView("archive");
  }

  function toggleArchive() {
    if (view === "archive") setView("sessions");
    else openArchive();
  }

  return (
    <div className="window">
      <Backdrop />
      <TopBar
        context={
          view === "archive"
            ? ARCHIVE_LABEL
            : view === "review"
              ? REVIEW_LABEL
              : (found?.session.name ?? current ?? SESSIONS_LABEL)
        }
        status={status}
        attentionCount={spots.length}
        onJump={jump}
        collapsed={collapsed}
        onCollapse={() => setCollapsed((value) => !value)}
        reviewing={view === "review"}
        onReview={toggleReview}
        archiving={view === "archive"}
        onArchive={toggleArchive}
        wide={wide}
      />
      <div
        className={`shell ${
          view === "archive"
            ? "at-archive"
            : view === "review"
              ? "at-review"
              : selected
                ? "at-session"
                : "at-list"
        }${collapsed ? " sidebar-collapsed" : ""}`}
      >
        {current && (
          <Sidebar
            store={store}
            state={state}
            environment={current}
            onEnvironment={(name) => {
              setEnvironment(name);
              open(undefined);
            }}
            selected={selected}
            onSelect={open}
            onJump={jump}
            onOpenTarget={openTarget}
            onArchive={openArchive}
            attentionCount={spots.length}
            wide={wide}
          />
        )}
        {view === "archive" && current ? (
          <ArchiveView
            store={store}
            state={state}
            environment={current}
            group={archiveGroup}
            onClose={() => setView("sessions")}
          />
        ) : view === "review" && current ? (
          <ReviewView
            store={store}
            state={state}
            environment={current}
            group={foundHere?.session.group ?? undefined}
            wide={wide}
            onClose={() => setView("sessions")}
          />
        ) : (
          <SessionArea
            store={store}
            state={state}
            selected={selected}
            picked={picked}
            onPick={setPicked}
            onBack={() => open(undefined)}
            wide={wide}
          />
        )}
      </div>
      <CommandPalette
        open={paletteOpen}
        state={state}
        selected={selected}
        mac={mac}
        onClose={() => setPaletteOpen(false)}
        onOpen={(place, terminal) => {
          if (place) setEnvironment(place.environment);
          open(place, terminal);
        }}
        onJump={jump}
        onNewSession={newSession}
        onTogglePanel={togglePanel}
        onReview={() => setView("review")}
        onArchive={() => openArchive()}
      />
      <ToastStack lifetime={toastLifetime} />
      <DelegationInbox />
      <DialogHost />
    </div>
  );
}
