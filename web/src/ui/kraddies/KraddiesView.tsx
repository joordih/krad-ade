import { useEffect, useMemo, useState } from "react";
import type { Automation } from "../../protocol/Automation";
import type { AutomationKey } from "../../protocol/AutomationKey";
import type { Kraddie } from "../../protocol/Kraddie";
import type { KraddieId } from "../../protocol/KraddieId";
import type { KraddieRun } from "../../protocol/KraddieRun";
import { chatHarnesses } from "../../state/harnesses";
import { confirmDialog } from "../../state/dialogs";
import {
  deleteAutomationCommand,
  deleteKraddieCommand,
  forgetDigestCommand,
  forgetKraddieMemoryCommand,
  importKraddieCommand,
  openKraddieChatCommand,
  rememberKraddieCommand,
  resetKraddieConversationCommand,
  reviseDigestCommand,
  reviseKraddieMemoryCommand,
  runAutomationCommand,
  runKraddieCommand,
  saveAutomationCommand,
  saveKraddieCommand,
  setKraddieCompassCommand,
  shareKraddieMemoryCommand,
  switchAutomationCommand,
  useNotesCommand,
} from "../../state/commands/kraddies";
import { stopRunCommand } from "../../state/kraddieRuns";
import {
  automationOf,
  defaultSettings,
  kraddieKey,
  kraddieStates,
  slugOf,
} from "../../state/kraddies";
import { EMPTY_VIEW } from "../../state/runtimeView";
import { LOCAL, type AppState, type AppStore } from "../../state/store";
import { messageOf, pushToast } from "../../state/toasts";
import { Icon } from "../primitives/Icon";
import { sendCommand } from "../primitives/send";
import { AutomationEditor, type AutomationEditorResult } from "./AutomationEditor";
import { AutomationsBoard } from "./AutomationsBoard";
import { KraddieCard } from "./KraddieCard";
import { KraddieEditor, type KraddieEditorResult } from "./KraddieEditor";
import { KraddieMemoryView } from "./KraddieMemoryView";
import { KraddieProfile } from "./KraddieProfile";
import { KraddieTranscript } from "./KraddieTranscript";

type Tab = "den" | "automations" | "memory";
type EditorState = { replaced: string | null } | null;
type AutomationEdit = { key?: AutomationKey } | null;

const TITLE = "Kraddies";
const SUBTITLE = "Little workers with a face, keepsakes and routines of their own";
const HATCH = "Hatch a Kraddie";
const EMPTY_TITLE = "No Kraddies hatched yet";
const EMPTY_TEXT =
  "A Kraddie keeps its own routines, notes and face. Hatch one, name it and give it a repository to look after.";
const TABS: ReadonlyArray<{ id: Tab; label: string }> = [
  { id: "den", label: "Den" },
  { id: "automations", label: "Automations" },
  { id: "memory", label: "Memory" },
];

export function KraddiesView({
  store,
  state,
  environment,
}: {
  store: AppStore;
  state: AppState;
  environment: string | undefined;
}) {
  const view = state.views[LOCAL] ?? EMPTY_VIEW;
  const kraddies = kraddieStates(view);
  const canDrive = store.client(LOCAL)?.permissions?.includes("drive") ?? false;
  const settings = view?.snapshot?.settings;
  const harnesses = useMemo(() => chatHarnesses(settings), [settings]);
  const [tab, setTab] = useState<Tab>("den");
  const [selected, setSelected] = useState<string>();
  const [memoryId, setMemoryId] = useState<string>();
  const [editor, setEditor] = useState<EditorState>(null);
  const [automationEdit, setAutomationEdit] = useState<AutomationEdit>(null);
  const [transcript, setTranscript] = useState<KraddieRun>();
  const [now, setNow] = useState(() => new Date());

  useEffect(() => {
    const tick = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(tick);
  }, []);

  const chosen = kraddies.find((known) => kraddieKey(known) === selected);
  const memoryKraddie = kraddies.find((known) => kraddieKey(known) === (memoryId ?? selected)) ?? kraddies[0];
  const editingAutomation = automationEdit?.key ? automationOf(view, automationEdit.key) : undefined;
  const automationForm =
    automationEdit !== null ? (
      <AutomationEditor
        editing={
          editingAutomation ? { key: editingAutomation.key, automation: editingAutomation.state.automation } : undefined
        }
        kraddies={kraddies}
        harnesses={harnesses}
        canDrive={canDrive}
        onCancel={() => setAutomationEdit(null)}
        onSave={saveAutomation}
      />
    ) : null;

  function fail(error: unknown) {
    pushToast({ level: "error", text: messageOf(error) });
  }

  function saveKraddie(result: KraddieEditorResult) {
    const id = slugOf(result.kraddie.name);
    store
      .send(LOCAL, saveKraddieCommand(result.kraddie, result.replaced))
      .then(() => {
        if (result.compass) sendCommand(store, LOCAL, setKraddieCompassCommand(id, result.compass));
        for (const note of result.notes) sendCommand(store, LOCAL, rememberKraddieCommand(id, note));
        setEditor(null);
        setSelected(id);
        setTab("den");
      })
      .catch(fail);
  }

  async function removeKraddie(id: KraddieId, name: string) {
    const ok = await confirmDialog({
      title: `Say goodbye to ${name}?`,
      detail: "Its routines, keepsakes and chat digests go with it. This cannot be undone.",
      confirmLabel: "Delete",
      tone: "destructive",
    });
    if (!ok) return;
    sendCommand(store, LOCAL, deleteKraddieCommand(id));
    if (selected === id) setSelected(undefined);
    if (memoryId === id) setMemoryId(undefined);
    setEditor(null);
  }

  async function removeAutomation(key: AutomationKey) {
    const name = automationOf(view, key)?.state.automation.name ?? "this automation";
    const ok = await confirmDialog({
      title: `Delete ${name}?`,
      detail: "Its run history goes with it.",
      confirmLabel: "Delete",
      tone: "destructive",
    });
    if (!ok) return;
    sendCommand(store, LOCAL, deleteAutomationCommand(key));
    setAutomationEdit(null);
  }

  function saveAutomation(result: AutomationEditorResult) {
    sendCommand(store, LOCAL, saveAutomationCommand(result.kraddie, result.automation, result.previous));
    setAutomationEdit(null);
  }

  function toggleKraddie(id: string, awake: boolean) {
    const kraddie = kraddies.find((known) => kraddieKey(known) === id);
    if (!kraddie) return;
    sendCommand(store, LOCAL, saveKraddieCommand({ ...kraddie.kraddie, switch: awake ? "on" : "off" }, id));
  }

  function openMemory(id: string) {
    setMemoryId(id);
    setTab("memory");
  }

  function runKraddie(id: string) {
    sendCommand(store, LOCAL, runKraddieCommand(id));
  }

  function stopRun(run: KraddieRun) {
    const command = stopRunCommand(run);
    if (command) sendCommand(store, LOCAL, command);
  }

  function importKraddie(kraddie: Kraddie, automations: Automation[]) {
    store
      .send(LOCAL, importKraddieCommand(kraddie, automations))
      .then(() => {
        setSelected(slugOf(kraddie.name));
        pushToast({ level: "info", text: `${kraddie.name} moved in` });
      })
      .catch(fail);
  }

  function useNotes(titles: string[]) {
    store
      .send(LOCAL, useNotesCommand(titles))
      .then(() => pushToast({ level: "info", text: "The Kraddie can reach those notes now" }))
      .catch(fail);
  }

  return (
    <main className="main kraddies-main">
      <nav className="kraddies-tabs" aria-label="Kraddies sections">
        {TABS.map((item) => (
          <button
            className={`kraddies-tab${tab === item.id ? " active" : ""}`}
            key={item.id}
            aria-current={tab === item.id ? "page" : undefined}
            onClick={() => setTab(item.id)}
          >
            {item.label}
          </button>
        ))}
      </nav>

      {tab === "den" && (
        <>
          {automationForm}
          {editor !== null ? (
            <KraddieEditor
              editing={editor.replaced ? kraddies.find((known) => kraddieKey(known) === editor.replaced) : undefined}
              view={view}
              harnesses={harnesses}
              environments={view.environments}
              canDrive={canDrive}
              onCancel={() => setEditor(null)}
              onSave={saveKraddie}
            />
          ) : chosen ? (
            <KraddieProfile
              kraddie={chosen}
              now={now}
              environment={environment}
              canDrive={canDrive}
              onBack={() => setSelected(undefined)}
              onEdit={() => setEditor({ replaced: kraddieKey(chosen) })}
              onDelete={() => void removeKraddie(kraddieKey(chosen), chosen.kraddie.name)}
              onRun={() => runKraddie(kraddieKey(chosen))}
              onReset={() => resetConversation(chosen.kraddie.name, kraddieKey(chosen))}
              onOpenChat={() => {
                if (environment) sendCommand(store, LOCAL, openKraddieChatCommand(kraddieKey(chosen), environment));
              }}
              onMemory={() => openMemory(kraddieKey(chosen))}
              onNewAutomation={() => setAutomationEdit({})}
              onEditAutomation={(key) => setAutomationEdit({ key })}
              onRunAutomation={(key) => runAutomation(key)}
              onStopRun={stopRun}
              onTranscriptRun={setTranscript}
              onToggleAutomation={(key, on) => sendCommand(store, LOCAL, switchAutomationCommand(key, on ? "on" : "off"))}
              onImport={importKraddie}
              onUseNotes={useNotes}
            />
          ) : (
            <section className="kraddies-den">
              <header className="kraddies-head">
                <div className="kraddies-head-text">
                  <h2>{TITLE}</h2>
                  <p>{SUBTITLE}</p>
                </div>
                {kraddies.length > 0 && (
                  <button className="kraddie-button primary" disabled={!canDrive} onClick={() => setEditor({ replaced: null })}>
                    <Icon name="kraddie" size="sm" /> {HATCH}
                  </button>
                )}
              </header>
              {kraddies.length === 0 ? (
                <div className="kraddie-empty">
                  <p className="kraddie-empty-title">{EMPTY_TITLE}</p>
                  <p className="kraddie-empty-text">{EMPTY_TEXT}</p>
                  <button className="kraddie-button primary" disabled={!canDrive} onClick={() => setEditor({ replaced: null })}>
                    <Icon name="kraddie" size="sm" /> {HATCH}
                  </button>
                </div>
              ) : (
                <div className="kraddies-grid">
                  {kraddies.map((kraddie) => (
                    <KraddieCard
                      kraddie={kraddie}
                      now={now}
                      canDrive={canDrive}
                      key={kraddieKey(kraddie)}
                      onOpen={() => setSelected(kraddieKey(kraddie))}
                      onEdit={() => setEditor({ replaced: kraddieKey(kraddie) })}
                      onDelete={() => void removeKraddie(kraddieKey(kraddie), kraddie.kraddie.name)}
                      onRun={() => runKraddie(kraddieKey(kraddie))}
                      onToggle={(awake) => toggleKraddie(kraddieKey(kraddie), awake)}
                    />
                  ))}
                </div>
              )}
            </section>
          )}
        </>
      )}

      {tab === "automations" && (
        <>
          {automationForm}
          <AutomationsBoard
            view={view}
            now={now}
            canDrive={canDrive}
            onCompose={() => setAutomationEdit({})}
            onEdit={(key) => setAutomationEdit({ key })}
            onRun={(key, prompt) => sendCommand(store, LOCAL, runAutomationCommand(key, prompt))}
            onStopRun={stopRun}
            onTranscriptRun={setTranscript}
            onToggle={(key, on) => sendCommand(store, LOCAL, switchAutomationCommand(key, on ? "on" : "off"))}
            onDelete={(key) => void removeAutomation(key)}
          />
        </>
      )}

      {tab === "memory" && (
        <section className="kraddies-memory">
          {kraddies.length === 0 ? (
            <div className="kraddie-empty">
              <p className="kraddie-empty-title">No Kraddies yet</p>
              <p className="kraddie-empty-text">Hatch one first: its compass and keepsakes live here.</p>
            </div>
          ) : (
            <>
              <div className="kraddies-picker">
                {kraddies.map((kraddie) => (
                  <button
                    className={`kraddies-picker-item${
                      memoryKraddie && kraddieKey(memoryKraddie) === kraddieKey(kraddie) ? " active" : ""
                    }`}
                    key={kraddieKey(kraddie)}
                    onClick={() => setMemoryId(kraddieKey(kraddie))}
                  >
                    {kraddie.kraddie.name}
                  </button>
                ))}
              </div>
              {memoryKraddie && (
                <KraddieMemoryView
                  key={kraddieKey(memoryKraddie)}
                  kraddie={memoryKraddie}
                  view={view}
                  now={now}
                  canDrive={canDrive}
                  onBack={() => setTab("den")}
                  onSetCompass={(text) => sendCommand(store, LOCAL, setKraddieCompassCommand(kraddieKey(memoryKraddie), text))}
                  onRemember={(text) => sendCommand(store, LOCAL, rememberKraddieCommand(kraddieKey(memoryKraddie), text))}
                  onReviseMemory={(index, was, text) =>
                    sendCommand(
                      store,
                      LOCAL,
                      reviseKraddieMemoryCommand(kraddieKey(memoryKraddie), { index, text: was }, text),
                    )
                  }
                  onForgetMemory={(index, text) =>
                    sendCommand(store, LOCAL, forgetKraddieMemoryCommand(kraddieKey(memoryKraddie), { index, text }))
                  }
                  onShare={(from, on) =>
                    sendCommand(store, LOCAL, shareKraddieMemoryCommand(kraddieKey(memoryKraddie), from, on ? "on" : "off"))
                  }
                  onDigests={(automatic) =>
                    sendCommand(
                      store,
                      LOCAL,
                      saveKraddieCommand(
                        {
                          ...memoryKraddie.kraddie,
                          settings: {
                            ...(memoryKraddie.kraddie.settings ?? defaultSettings()),
                            digests: automatic ? "automatic" : "off",
                          },
                        },
                        kraddieKey(memoryKraddie),
                      ),
                    )
                  }
                  onReviseDigest={(digest, text) =>
                    sendCommand(store, LOCAL, reviseDigestCommand({ kraddie: kraddieKey(memoryKraddie) }, digest, text))
                  }
                  onForgetDigest={(digest) =>
                    sendCommand(store, LOCAL, forgetDigestCommand({ kraddie: kraddieKey(memoryKraddie) }, digest))
                  }
                />
              )}
            </>
          )}
        </section>
      )}
      {transcript ? (
        <KraddieTranscript
          store={store}
          run={transcript}
          environment={environment}
          onClose={() => setTranscript(undefined)}
        />
      ) : null}
    </main>
  );

  function runAutomation(key: AutomationKey) {
    sendCommand(store, LOCAL, runAutomationCommand(key));
  }

  function resetConversation(name: string, id: string) {
    void confirmDialog({
      title: `Reset ${name}'s conversation?`,
      detail: "It starts its next chat with a clean slate. Its compass and keepsakes stay.",
      confirmLabel: "Reset",
      tone: "destructive",
    }).then((ok) => {
      if (ok) sendCommand(store, LOCAL, resetKraddieConversationCommand(id));
    });
  }
}
