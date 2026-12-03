import { useEffect, useMemo, useState } from "react";
import type { AgentPreset } from "../protocol/AgentPreset";
import type { AgentRef } from "../protocol/AgentRef";
import type { AttentionTarget } from "../protocol/AttentionTarget";
import { RuntimeClient } from "../runtime/client";
import { registerWorker } from "../runtime/push";
import { dismissAttentionCommand, seenAttentionCommand } from "../state/commands/attention";
import { checkHarnessHealthCommand } from "../state/commands/health";
import { newTerminalCommands, selectSessionCommand } from "../state/commands/sessions";
import { ARCHIVE_NO_GROUP_TEXT } from "../state/archive";
import { cloudSessionPlace } from "../state/cloud";
import { saveSettingsCommand } from "../state/commands/settings";
import { CHECKED_HARNESSES, healthCheckFor, healthPlaceOf } from "../state/health";
import { usageSettingsOf } from "../state/usage";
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
import { HarnessHealthView } from "./health/HarnessHealthView";
import { HarnessOnboardingSheet } from "./health/HarnessOnboardingSheet";
import { useHarnessOnboarding } from "./health/useHarnessOnboarding";
import { CommandPalette } from "./palette/CommandPalette";
import { Pairing } from "./pairing/Pairing";
import { sendCommand, sendCommands, warn } from "./primitives/send";
import { CloudPatchSheet } from "./cloud/CloudPatchSheet";
import { CloudView } from "./cloud/CloudView";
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
import { UsageBar } from "./usage/UsageBar";
import { VariantsView } from "./variants/VariantsView";
import { DelegationInbox } from "./workers/DelegationInbox";

const BUILD = `krad-web-${__KRAD_WEB_VERSION__}`;
const SESSIONS_LABEL = "Sessions";
const REVIEW_LABEL = "Review";
const ARCHIVE_LABEL = "Archive";
const HEALTH_LABEL = "Harness health";
const CLOUD_LABEL = "Cloud";
const VARIANTS_LABEL = "Variants";
const HELPER_NO_SESSION = "Open a session first";
const HELPER_PRESET: AgentPreset = "Shell";
const VARIANT_GONE = "That variant is no longer open";
type ShellView = "sessions" | "review" | "archive" | "health" | "cloud" | "variants";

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

  const openedCloud = state.views[LOCAL]?.cloud.opened;
  const patchDraft = state.views[LOCAL]?.cloud.drafts[0];

  useEffect(() => {
    if (!openedCloud) return;
    setEnvironment(openedCloud.environment);
    setView("sessions");
  }, [openedCloud]);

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
  const localView = state.views[LOCAL];
  const paired = localView?.snapshot !== undefined;
  const foundHere = found && found.environment.name === current && selected?.runtime === LOCAL ? found : undefined;
  const currentEnvironment = localView?.environments.find((known) => known.name === current);
  const groupRoot = foundHere?.session.group
    ? currentEnvironment?.groups.find((group) => group.id === foundHere.session.group)?.root
    : undefined;
  const healthPlace = healthPlaceOf(currentEnvironment, groupRoot);
  const healthChecking = CHECKED_HARNESSES.some(
    (harness) => healthCheckFor(localView?.health ?? [], healthPlace, harness)?.state === "checking",
  );
  const onboarding = useHarnessOnboarding(store, state);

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

  function helperTerminal(label: string, focus = true): AgentRef | undefined {
    const environments = state.views[LOCAL]?.environments ?? [];
    const wanted = selected?.runtime === LOCAL ? selected.environment : current;
    const environment = environments.find((known) => known.name === wanted) ?? environments[0];
    const sessionId =
      selected?.runtime === LOCAL && selected.environment === environment?.name
        ? selected.session
        : environment?.sessions?.[0]?.id;
    const session = environment?.sessions?.find((known) => known.id === sessionId);
    if (!environment || !session) {
      pushToast({ level: "warning", text: HELPER_NO_SESSION });
      return undefined;
    }
    const terminal = environment.next_id;
    sendCommands(
      store,
      LOCAL,
      newTerminalCommands(environment.name, terminal, session.group ?? null, HELPER_PRESET, label, null),
    );
    if (focus) open({ runtime: LOCAL, environment: environment.name, session: session.id }, terminal);
    return { environment: environment.name, terminal };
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

<<<<<<< HEAD
  function checkHealth() {
    if (!current) return;
    sendCommand(store, LOCAL, checkHarnessHealthCommand(current, groupRoot));
  }

  function openHealth() {
    setView("health");
    checkHealth();
  }

  function toggleHealth() {
    if (view === "health") {
      setView("sessions");
      return;
    }
    openHealth();
  }

  function toggleUsage() {
    const settings = localView?.snapshot?.settings;
    if (!settings) return;
    const plan = usageSettingsOf(settings);
    const indicator = plan.indicator === "Shown" ? "Hidden" : "Shown";
    sendCommand(store, LOCAL, saveSettingsCommand({ ...settings, plan_usage: { ...plan, indicator } }));
  }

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

  function toggleCloud() {
    setView((shown) => (shown === "cloud" ? "sessions" : "cloud"));
  }

  function openCloudSession(session: Parameters<typeof cloudSessionPlace>[0]) {
    open(cloudSessionPlace(session));
  }

  function toggleVariants() {
    setView((shown) => (shown === "variants" ? "sessions" : "variants"));
  }

  function openVariantTerminal(terminal: number) {
    if (!current) return;
    const session = terminalSession(state, LOCAL, current, terminal);
    if (!session) {
      warn(VARIANT_GONE);
      return;
    }
    open({ runtime: LOCAL, environment: current, session: session.id }, terminal);
  }

  const canDrive = store.client(LOCAL)?.permissions?.includes("drive") ?? false;

  return (
    <div className="window">
      <Backdrop />
      <TopBar
        context={
          view === "archive"
            ? ARCHIVE_LABEL
            : view === "health"
              ? HEALTH_LABEL
              : view === "cloud"
                ? CLOUD_LABEL
                : view === "variants"
                  ? VARIANTS_LABEL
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
        harnessing={view === "health"}
        onHealth={toggleHealth}
        clouding={view === "cloud"}
        onCloud={toggleCloud}
        viewingVariants={view === "variants"}
        onVariants={toggleVariants}
        wide={wide}
      />
      <div
        className={`shell ${
          view === "archive"
            ? "at-archive"
            : view === "cloud"
              ? "at-cloud"
              : view === "variants"
                ? "at-variants"
                : view === "review" || view === "health"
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
        ) : view === "variants" && current ? (
          <VariantsView
            store={store}
            state={state}
            environment={current}
            group={foundHere?.session.group ?? undefined}
            canDrive={canDrive}
            onOpenTerminal={openVariantTerminal}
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
        ) : view === "health" ? (
          <HarnessHealthView
            health={localView?.health ?? []}
            place={healthPlace}
            checking={healthChecking}
            onCheck={checkHealth}
          />
        ) : view === "cloud" ? (
          <CloudView
            store={store}
            state={state}
            wide={wide}
            onClose={() => setView("sessions")}
            onOpen={openCloudSession}
            onHelperTerminal={helperTerminal}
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
      <UsageBar store={store} view={localView} environment={current} />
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
        onToggleUsage={toggleUsage}
        onHealth={openHealth}
        onCloud={() => setView("cloud")}
        onVariants={() => setView("variants")}
      />
      <ToastStack lifetime={toastLifetime} />
      <DelegationInbox />
      <DialogHost />
      {onboarding.show && (
        <HarnessOnboardingSheet
          health={localView?.health ?? []}
          onCheck={onboarding.recheck}
          onDismiss={onboarding.dismiss}
        />
      )}
      {patchDraft !== undefined && <CloudPatchSheet draft={patchDraft} onAnswer={(draft, answer) => store.answerPatch(draft, answer)} />}
    </div>
  );
}
