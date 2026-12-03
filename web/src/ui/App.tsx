import { useEffect, useMemo, useState } from "react";
import type { AttentionTarget } from "../protocol/AttentionTarget";
import { RuntimeClient } from "../runtime/client";
import { registerWorker } from "../runtime/push";
import { ARCHIVE_NO_GROUP_TEXT } from "../state/archive";
import { dismissAttentionCommand, seenAttentionCommand } from "../state/commands/attention";
import { checkHarnessHealthCommand } from "../state/commands/health";
import { selectSessionCommand } from "../state/commands/sessions";
import { saveSettingsCommand } from "../state/commands/settings";
import { cloudSessionPlace } from "../state/cloud";
import { CHECKED_HARNESSES, healthCheckFor, healthPlaceOf } from "../state/health";
import { listedEnvironment, nextJump, reachableSpots } from "../state/jump";
import { isMacPlatform, TOGGLE_PANEL_EVENT } from "../state/keymap";
import type { PaletteCommand } from "../state/palette";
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
import { usageSettingsOf } from "../state/usage";
import { CloudPatchSheet } from "./cloud/CloudPatchSheet";
import { createHelperTerminal } from "./cloud/helperTerminal";
import { DialogHost } from "./dialogs/DialogHost";
import { HarnessOnboardingSheet } from "./health/HarnessOnboardingSheet";
import { useHarnessOnboarding } from "./health/useHarnessOnboarding";
import { CommandPalette } from "./palette/CommandPalette";
import { Pairing } from "./pairing/Pairing";
import { sendCommand, warn } from "./primitives/send";
import { SessionArea } from "./session/SessionArea";
import { pairingCodeFromHash } from "./shell/address";
import { Backdrop } from "./shell/Backdrop";
import { SESSIONS_LABEL, shellClass, shellLabel, type ShellSectionView, type ShellView } from "./shell/shellViews";
import { TopBar } from "./shell/TopBar";
import { useGlobalShortcuts } from "./shell/useGlobalShortcuts";
import { useSelected } from "./shell/useSelected";
import { useWide } from "./shell/useWide";
import { ViewRouter } from "./shell/ViewRouter";
import { startSession } from "./sidebar/newSession";
import { Sidebar } from "./sidebar/Sidebar";
import { ToastStack } from "./toasts/ToastStack";
import { UsageBar } from "./usage/UsageBar";
import { DelegationInbox } from "./workers/DelegationInbox";

const BUILD = `krad-web-${__KRAD_WEB_VERSION__}`;
const VARIANT_GONE = "That variant is no longer open";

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
  const toastPlacement = state.views[LOCAL]?.snapshot?.settings.toasts?.placement;
  const settings = state.views[LOCAL]?.snapshot?.settings;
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
    onSettings: () => setView("settings"),
    onView: toggleView,
    onTab: pickTab,
    onSidebar: () => {
      if (wide) setCollapsed((value) => !value);
      else open(undefined);
    },
  });

  if (status.status === "refused" || linked !== undefined || !paired) {
    return (
      <>
        <Backdrop settings={settings} />
        <Pairing status={status} />
        <ToastStack lifetime={toastLifetime} placement={toastPlacement} />
      </>
    );
  }

  function open(next: SessionPlace | undefined, terminal?: number) {
    setPicked(terminal);
    if (next) sendCommand(store, next.runtime, selectSessionCommand(next.environment, next.session));
    setSelected(next);
    setView("sessions");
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
    sendCommand(store, next.spot.runtime, seenAttentionCommand(next.spot.target));
  }

  function newSession() {
    if (!current) return;
    const group = selected?.runtime === LOCAL && found?.environment.name === current ? (found.session.group ?? null) : null;
    startSession(store, state, current, group, open);
  }

  function pickTab(slot: number) {
    if (!found) return;
    const node = sessionNodes(found.environment, found.session)[slot - 1];
    if (!node) return;
    setPicked(node.id);
    setView("sessions");
  }

  function checkHealth() {
    if (!current) return;
    sendCommand(store, LOCAL, checkHarnessHealthCommand(current, groupRoot));
  }

  function openHealth() {
    setView("health");
    checkHealth();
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

  function toggleView(next: ShellSectionView) {
    if (next === "archive" && view !== "archive") {
      openArchive();
      return;
    }
    if (next === "health" && view !== "health") {
      openHealth();
      return;
    }
    setView((shown) => (shown === next ? "sessions" : next));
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

  const helperTerminal = createHelperTerminal({ store, state, selected, current, open });

  function runCommand(command: PaletteCommand) {
    if (command === "new-session") newSession();
    else if (command === "next-attention") jump();
    else if (command === "toggle-panel") dispatchEvent(new Event(TOGGLE_PANEL_EVENT));
    else if (command === "review") setView("review");
    else if (command === "archive") openArchive();
    else if (command === "notes") setView("notes");
    else if (command === "toggle-usage") toggleUsage();
    else if (command === "harness-health") openHealth();
    else if (command === "cloud") setView("cloud");
    else if (command === "variants") setView("variants");
    else if (command === "kraddies") setView("kraddies");
    else if (command === "settings") setView("settings");
  }

  const context = view === "sessions" ? (found?.session.name ?? current ?? SESSIONS_LABEL) : shellLabel(view);
  const overlaid =
    view !== "sessions" &&
    (view === "health" || view === "cloud" || view === "kraddies" || view === "settings" || current !== undefined);

  return (
    <div className="window">
      <Backdrop settings={settings} />
      <TopBar
        context={context}
        status={status}
        attentionCount={spots.length}
        onJump={jump}
        collapsed={collapsed}
        onCollapse={() => setCollapsed((value) => !value)}
        view={view}
        onView={toggleView}
        wide={wide}
      />
      <div className={`shell ${shellClass(view, selected !== undefined)}${collapsed ? " sidebar-collapsed" : ""}`}>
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
        {overlaid ? (
          <ViewRouter
            view={view}
            store={store}
            state={state}
            environment={current}
            wide={wide}
            group={foundHere?.session.group ?? undefined}
            archiveGroup={archiveGroup}
            canDrive={store.client(LOCAL)?.permissions?.includes("drive") ?? false}
            health={localView?.health ?? []}
            place={healthPlace}
            checking={healthChecking}
            onCheck={checkHealth}
            onClose={() => setView("sessions")}
            onOpenCloud={(session) => open(cloudSessionPlace(session))}
            onOpenCloudView={() => setView("cloud")}
            onOpenReviewView={() => setView("review")}
            onHelperTerminal={helperTerminal}
            onVariantTerminal={openVariantTerminal}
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
        onCommand={runCommand}
      />
      <ToastStack lifetime={toastLifetime} placement={toastPlacement} />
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
