import { useEffect, useMemo, useRef, useState } from "react";
import type { AttentionTarget } from "../protocol/AttentionTarget";
import type { FileOpening } from "../protocol/FileOpening";
import { RuntimeClient } from "../runtime/client";
import { registerWorker } from "../runtime/push";
import { ARCHIVE_NO_GROUP_TEXT } from "../state/archive";
import { dismissAttentionCommand, seenAttentionCommand } from "../state/commands/attention";
import { indexFilesCommand } from "../state/commands/files";
import { checkHarnessHealthCommand } from "../state/commands/health";
import { saveSettingsCommand } from "../state/commands/settings";
import { cloudSessionPlace } from "../state/cloud";
import { CHECKED_HARNESSES, healthCheckFor, healthPlaceOf } from "../state/health";
import { listedEnvironment, nextJump, reachableSpots } from "../state/jump";
import { isMacPlatform, NEW_CHAT_EVENT, SPLIT_PANE_EVENT, TOGGLE_PANEL_EVENT } from "../state/keymap";
import {
  currentNavigation,
  EMPTY_NAVIGATION,
  pushNavigation,
  stepNavigation,
  type Navigation,
  type NavigationDirection,
} from "../state/navigation";
import type { PaletteCommand } from "../state/palette";
import { readSidebarCollapsed, writeSidebarCollapsed } from "../state/shellPrefs";
import { openSidePanel } from "../state/sidePanel";
import {
  applyTextZoom,
  largerTextZoom,
  readTextZoom,
  resetTextZoom,
  smallerTextZoom,
  writeTextZoom,
} from "../state/textZoom";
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
import { usageBarShown, usageSettingsOf } from "../state/usage";
import { CloudPatchSheet } from "./cloud/CloudPatchSheet";
import { createHelperTerminal } from "./cloud/helperTerminal";
import { DialogHost } from "./dialogs/DialogHost";
import { useFilesPanel } from "./files/useFilesPanel";
import { HarnessOnboardingSheet } from "./health/HarnessOnboardingSheet";
import { useHarnessOnboarding } from "./health/useHarnessOnboarding";
import { CommandPalette, type PaletteMode } from "./palette/CommandPalette";
import { Pairing } from "./pairing/Pairing";
import { PromptCard } from "./prompts/PromptCard";
import { sendCommand, warn } from "./primitives/send";
import { SessionArea, type QuickOpenRequest } from "./session/SessionArea";
import { useSettingsGuard } from "./settings/useSettingsGuard";
import { pairingCodeFromHash } from "./shell/address";
import { Backdrop } from "./shell/Backdrop";
import { shellClass, type ShellSectionView, type ShellView } from "./shell/shellViews";
import { TopBar } from "./shell/TopBar";
import { useBackdropImage } from "./shell/useBackdropImage";
import { useGlobalShortcuts } from "./shell/useGlobalShortcuts";
import { useSelected } from "./shell/useSelected";
import { useWide } from "./shell/useWide";
import { ViewRouter } from "./shell/ViewRouter";
import { workspaceEntries } from "./shell/workspaces";
import { AttentionInbox } from "./sidebar/AttentionInbox";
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
  const files = useFilesPanel(wide);
  const [environment, setEnvironment] = useState<string>();
  const [selected, setSelected] = useSelected();
  const [picked, setPicked] = useState<number>();
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [paletteMode, setPaletteMode] = useState<PaletteMode>("all");
  const [collapsed, setCollapsed] = useState(readSidebarCollapsed);
  const [inboxOpen, setInboxOpen] = useState(false);
  const [view, setView] = useState<ShellView>("sessions");
  const [archiveGroup, setArchiveGroup] = useState<number>();
  const settingsGuard = useSettingsGuard();
  const [fileIndex, setFileIndex] = useState<{ root: string; files: string[] }>();
  const [indexing, setIndexing] = useState(false);
  const [fileProblem, setFileProblem] = useState<string>();
  const [fileRequest, setFileRequest] = useState<QuickOpenRequest>();
  const [textZoom, setTextZoom] = useState(readTextZoom);
  const [navigation, setNavigation] = useState<Navigation>(EMPTY_NAVIGATION);
  const [tabSlot, setTabSlot] = useState<HTMLElement | null>(null);
  const quickRequest = useRef(0);
  const backdrop = useBackdropImage();

  useEffect(() => {
    applyTextZoom(document.documentElement, textZoom);
    writeTextZoom(localStorage, textZoom);
  }, [textZoom]);

  useEffect(() => {
    if (!selected) return;
    setNavigation((current) => pushNavigation(current, selected));
  }, [selected]);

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

  useEffect(() => {
    if (!selected || shown?.state !== "Done") return;
    sendCommand(store, selected.runtime, {
      area: "terminal",
      verb: "seen",
      terminal: { environment: selected.environment, terminal: shown.id },
    });
  }, [selected, shown, store]);
  const names = environmentNames(state);
  const fromSelection = selected?.runtime === LOCAL ? selected.environment : undefined;
  const current = fromSelection ?? (environment && names.includes(environment) ? environment : names[0]);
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
  const indexRoot = selected?.runtime === LOCAL ? groupRoot : undefined;
  const paletteFiles = fileIndex && fileIndex.root === indexRoot ? fileIndex.files : [];

  useEffect(() => {
    if (!paletteOpen || !selected || !indexRoot) {
      setIndexing(false);
      setFileProblem(undefined);
      return;
    }
    let live = true;
    setIndexing(true);
    setFileProblem(undefined);
    store
      .ask(selected.runtime, indexFilesCommand(selected.environment, indexRoot))
      .then((answer) => {
        if (!live) return;
        if (answer.kind === "indexed") setFileIndex({ root: indexRoot, files: answer.files });
        else setFileProblem("The files could not be listed.");
      })
      .catch(() => {
        if (live) setFileProblem("The files could not be listed.");
      })
      .finally(() => {
        if (live) setIndexing(false);
      });
    return () => {
      live = false;
    };
  }, [paletteOpen, selected, indexRoot, store]);

  useGlobalShortcuts({
    enabled: paired,
    mac,
    paletteOpen,
    onPalette: palette,
    onQuickOpen: quickOpen,
    onDismiss: () => setPaletteOpen(false),
    onJump: jump,
    onNewSession: newSession,
    onSettings: () => setView("settings"),
    onView: toggleView,
    onTab: pickTab,
    onSidebar: toggleSidebar,
    onInbox: () => setInboxOpen((open) => !open),
    onTextLarger: largerText,
    onTextSmaller: smallerText,
    onTextReset: resetText,
    onNavigateBack: () => navigate("back"),
    onNavigateForward: () => navigate("forward"),
  });

  if (status.status === "refused" || status.status === "incompatible" || linked !== undefined || !paired) {
    return (
      <>
        <Backdrop settings={settings} image={backdrop.image} />
        <Pairing status={status} paired={paired} />
        <ToastStack lifetime={toastLifetime} placement={toastPlacement} />
      </>
    );
  }

  async function leaveSettings(next: ShellView): Promise<boolean> {
    if (view !== "settings" || next === "settings") return true;
    return settingsGuard.confirm();
  }

  async function goTo(next: ShellView): Promise<boolean> {
    if (!(await leaveSettings(next))) return false;
    setView(next);
    return true;
  }

  async function open(next: SessionPlace | undefined, terminal?: number) {
    if (!(await leaveSettings("sessions"))) return;
    setPicked(terminal);
    if (next) {
      sendCommand(store, next.runtime, {
        area: "session",
        environment: next.environment,
        edit: { verb: "select", session: next.session },
      });
    }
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

  function palette() {
    setPaletteMode("all");
    setPaletteOpen((open) => !open);
  }

  function searchSessions() {
    setPaletteMode("sessions");
    setPaletteOpen(true);
  }

  function quickOpen() {
    setPaletteMode("files");
    setPaletteOpen(true);
  }

  function toggleSidebar() {
    if (!wide) {
      open(undefined);
      return;
    }
    setCollapsed((value) => {
      writeSidebarCollapsed(!value);
      return !value;
    });
  }

  async function requestFile(path: string, opening: FileOpening) {
    if (!selected) return;
    if (!(await leaveSettings("sessions"))) return;
    quickRequest.current += 1;
    setView("sessions");
    setFileRequest({ path, opening, nonce: quickRequest.current, onDone: () => setFileRequest(undefined) });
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

  function largerText() {
    setTextZoom((value) => largerTextZoom(value));
  }

  function smallerText() {
    setTextZoom((value) => smallerTextZoom(value));
  }

  function resetText() {
    setTextZoom(resetTextZoom());
  }

  function navigate(direction: NavigationDirection) {
    const next = stepNavigation(navigation, direction);
    if (next === navigation) return;
    const place = currentNavigation(next);
    setNavigation(next);
    if (!place) return;
    setEnvironment(place.environment);
    void open(place);
  }

  async function pickTab(slot: number) {
    if (!found) return;
    const node = sessionNodes(found.environment, found.session)[slot - 1];
    if (!node) return;
    if (!(await leaveSettings("sessions"))) return;
    setPicked(node.id);
    setView("sessions");
  }

  function checkHealth() {
    if (!current) return;
    sendCommand(store, LOCAL, checkHarnessHealthCommand(current, groupRoot));
  }

  async function openHealth() {
    if (!(await leaveSettings("health"))) return;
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

  async function openArchive(group?: number) {
    const target = group ?? foundHere?.session.group ?? undefined;
    if (target === undefined) {
      pushToast({ level: "warning", text: ARCHIVE_NO_GROUP_TEXT });
      return;
    }
    if (!(await leaveSettings("archive"))) return;
    setArchiveGroup(target);
    setView("archive");
  }

  async function toggleView(next: ShellSectionView) {
    if (next === "archive" && view !== "archive") {
      await openArchive();
      return;
    }
    if (next === "health" && view !== "health") {
      await openHealth();
      return;
    }
    const shown = view === next ? "sessions" : next;
    if (!(await leaveSettings(shown))) return;
    setView(shown);
  }

  async function goHome(workspace?: string) {
    if (!(await leaveSettings("sessions"))) return;
    setEnvironment(workspace ?? current);
    setPicked(undefined);
    setSelected(undefined);
    setView("sessions");
  }

  async function pickView(next: ShellView) {
    if (next === "archive") await openArchive();
    else if (next === "health") await openHealth();
    else if (next === "sessions" && !wide) await goHome();
    else await goTo(next);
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

  async function runCommand(command: PaletteCommand) {
    if (command === "new-session") newSession();
    else if (command === "next-attention") jump();
    else if (command === "toggle-panel") dispatchEvent(new Event(TOGGLE_PANEL_EVENT));
    else if (command === "review") await goTo("review");
    else if (command === "archive") await openArchive();
    else if (command === "notes") await goTo("notes");
    else if (command === "toggle-usage") toggleUsage();
    else if (command === "harness-health") await openHealth();
    else if (command === "cloud") await goTo("cloud");
    else if (command === "variants") await goTo("variants");
    else if (command === "kraddies") await goTo("kraddies");
    else if (command === "settings") await goTo("settings");
    else if (command === "attention-inbox") setInboxOpen((open) => !open);
    else if (command === "find-in-files") openSidePanel("search");
    else if (command === "toggle-activity") openSidePanel("changes");
    else if (command === "split-pane") dispatchEvent(new Event(SPLIT_PANE_EVENT));
    else if (command === "new-chat") dispatchEvent(new Event(NEW_CHAT_EVENT));
    else if (command === "text-larger") largerText();
    else if (command === "text-smaller") smallerText();
    else if (command === "text-reset") resetText();
    else if (command === "navigate-back") navigate("back");
    else if (command === "navigate-forward") navigate("forward");
  }

  const overlaid =
    view !== "sessions" &&
    (view === "health" || view === "cloud" || view === "kraddies" || view === "settings" || current !== undefined);
  const attentionInbox = inboxOpen ? (
    <AttentionInbox
      store={store}
      state={state}
      wide={wide}
      onClose={() => setInboxOpen(false)}
      onJump={jump}
      onOpen={openTarget}
    />
  ) : undefined;

  return (
    <div className="window">
      <Backdrop settings={settings} image={backdrop.image} />
      <TopBar
        status={status}
        attentionCount={spots.length}
        inboxOpen={inboxOpen}
        onInbox={() => setInboxOpen((open) => !open)}
        attentionInbox={wide ? undefined : attentionInbox}
        collapsed={collapsed}
        onCollapse={toggleSidebar}
        onAllSessions={() => void goHome()}
        onSearch={searchSessions}
        view={view}
        onView={(next) => void pickView(next)}
        usageShown={usageBarShown(settings)}
        onUsage={toggleUsage}
        workspaces={workspaceEntries(localView?.environments ?? [], localView?.snapshot?.hosts.hosts ?? [])}
        environment={current}
        onEnvironment={(name) => void goHome(name)}
        onTabSlot={setTabSlot}
        mac={mac}
        wide={wide}
      />
      <div className={`shell ${shellClass(view, selected !== undefined)}${collapsed ? " sidebar-collapsed" : ""}`}>
        {current && (
          <Sidebar
            store={store}
            state={state}
            environment={current}
            home={view === "sessions" && selected === undefined}
            selected={selected}
            onHome={() => void goHome()}
            onSearch={searchSessions}
            onNewSession={newSession}
            onSelect={open}
            onArchive={openArchive}
            backdrop={backdrop}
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
            onClose={() => void goTo("sessions")}
            onSettingsDirty={settingsGuard.setDirty}
            onOpenCloud={(session) => void open(cloudSessionPlace(session))}
            onOpenCloudView={() => void goTo("cloud")}
            onOpenReviewView={() => void goTo("review")}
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
            quickOpen={fileRequest}
            files={files}
            tabSlot={tabSlot}
            links={{ onNewSession: newSession, onArchive: openArchive, onVariants: () => void goTo("variants") }}
            onSearch={searchSessions}
            onSettings={() => void goTo("settings")}
            home={current}
          />
        )}
        {wide && attentionInbox}
      </div>
      <UsageBar store={store} view={localView} environment={current} />
      <CommandPalette
        open={paletteOpen}
        mode={paletteMode}
        state={state}
        selected={selected}
        mac={mac}
        files={paletteFiles}
        root={indexRoot ?? ""}
        indexing={indexing}
        fileProblem={fileProblem}
        onClose={() => setPaletteOpen(false)}
        onOpen={(place, terminal) => {
          if (place) setEnvironment(place.environment);
          open(place, terminal);
        }}
        onCommand={runCommand}
        onFile={requestFile}
      />
      <div className="prompt-overlay">
        {Object.entries(state.views).map(([runtime, view]) => (
          <PromptCard
            key={runtime}
            prompts={view.prompts}
            send={(command) => sendCommand(store, runtime as RuntimeKey, command)}
          />
        ))}
      </div>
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
