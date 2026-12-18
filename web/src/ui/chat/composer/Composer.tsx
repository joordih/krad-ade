import { useRef, useState, type ClipboardEvent, type KeyboardEvent } from "react";
import type { AgentRef } from "../../../protocol/AgentRef";
import type { ChatImage } from "../../../protocol/ChatImage";
import type { ChatState } from "../../../protocol/ChatState";
import type { Command } from "../../../protocol/Command";
import type { Host } from "../../../protocol/Host";
import type { Mention } from "../../../protocol/Mention";
import type { Session } from "../../../protocol/Session";
import { upload } from "../../../runtime/http";
import type { AppStore, RuntimeKey } from "../../../state/store";
import {
  attachImageCommand,
  interruptCommand,
  pickModelCommands,
  promptCommand,
  setAcpModeCommand,
  setAcpOptionCommand,
  setEffortCommand,
  setPermissionModeCommand,
  setThinkingCommand,
  sendNowCommand,
  unqueueCommand,
} from "../../../state/commands/chat";
import { hasRemote } from "../../../state/git";
import { environmentNamed } from "../../../state/environments";
import { harnessIcon, harnessTone, isAcpHarness } from "../../../state/harnesses";
import { newResumeId } from "../../../state/ids";
import type { RuntimeView } from "../../../state/runtimeView";
import { seedFor } from "../../../state/acp";
import { warn } from "../../primitives/send";
import { Icon } from "../../primitives/Icon";
import { acpControls, acpEffortPicks, acpFacts } from "./acp";
import { AcpModeControl, AcpOptionControl } from "./AcpControls";
import { imageFormatOf, pastedImageOf } from "../images";
import { AttachButton, Attachments } from "./Attachments";
import { chatModelFacts } from "./chatModels";
import { sendState } from "./controls";
import { EffortControl } from "./EffortControl";
import { ModeControl } from "./ModeControl";
import { ModelControl } from "./ModelControl";
import { toggledPreferences, type ModelChoice, type ModelMark } from "./models";
import { QueuedPrompts } from "./QueuedPrompts";
import { HERE, hostLabel, runOnChoices, runOnOffered, type RunOn } from "./runOn";
import { RunOnControl } from "./RunOnControl";
import { SendButton } from "./SendButton";
import { SuggestionMenu } from "./SuggestionMenu";
import { ThinkingControl } from "./ThinkingControl";
import { accepted, mentionText, skillMessage } from "./suggestions";
import { useSuggestions, type Suggestion } from "./useSuggestions";
import { UsageRing } from "./UsageRing";
import { useMedia } from "../../shell/useWide";
import { OrchestratorToggle } from "../../workers/OrchestratorToggle";

const PLACEHOLDER = "Ask anything…  @ for files, / for skills";
const DESCRIBED_QUERY = "(min-width: 1100px)";

export type ComposerPlace = {
  view: RuntimeView | undefined;
  host: Host | undefined;
  root: string | null;
  session: Session | undefined;
  fresh: boolean;
  switchable: boolean;
  inCloud: boolean;
  canDrive: boolean;
  canAdmin: boolean;
};

export function Composer({
  store,
  runtime,
  chat,
  state,
  attached,
  place,
  wide,
  send,
}: {
  store: AppStore;
  runtime: RuntimeKey;
  chat: AgentRef;
  state: ChatState | undefined;
  attached: ChatImage[];
  place: ComposerPlace;
  wide: boolean;
  send: (command: Command) => void;
}) {
  const [text, setText] = useState("");
  const [cursor, setCursor] = useState(0);
  const [paths, setPaths] = useState<string[]>([]);
  const [removed, setRemoved] = useState<string[]>([]);
  const [runOn, setRunOn] = useState<RunOn>(HERE);
  const [thinking, setThinking] = useState(true);
  const field = useRef<HTMLTextAreaElement>(null);
  const described = useMedia(DESCRIBED_QUERY);
  const snapshot = place.view?.snapshot;
  const settings = snapshot?.settings;
  const environment = environmentNamed(place.view?.environments, chat.environment);
  const harness = state?.harness;
  const working = state?.working ?? false;
  const facts = chatModelFacts(state, snapshot, {
    environment: chat.environment,
    host: place.host,
    switchable: place.switchable,
    inCloud: place.inCloud,
  });
  const acp = acpControls(state?.acp, seedFor(place.view?.acpSeeds ?? {}, place.host, harness));
  const acpOn = harness !== undefined && isAcpHarness(harness);
  const shownFacts = acpOn ? acpFacts(facts, acp.effort) : facts;
  const suggestions = useSuggestions({
    store,
    runtime,
    environment: chat.environment,
    root: place.root,
    harness,
    commands: state?.commands ?? [],
    skillSettings: settings?.skills,
    text,
    cursor,
  });
  const runners = settings?.cloud?.runners ?? [];
  const offered = runOnOffered({
    runners: runners.length,
    fresh: place.fresh,
    cloudSession: place.session?.cloud != null,
    remote: place.root !== null && place.host !== undefined && hasRemote(snapshot?.git ?? [], place.host, place.root),
  });
  const choices = offered ? runOnChoices(hostLabel(place.host), runners, snapshot?.runners.shown ?? []) : [];
  const images = attached.filter((image) => !removed.includes(image.path));
  const empty = text.trim().length === 0 && paths.length === 0 && images.length === 0;

  function edited(next: string, at: number) {
    setText(next);
    setCursor(at);
  }

  function submit() {
    const body = skillMessage(harness, text, suggestions.chatSkills, settings?.skills);
    const mentions: Mention[] = [...paths.map((path) => ({ Path: path })), ...images.map((image) => ({ Image: image }))];
    const command =
      offered && runOn.kind === "runner" && place.session
        ? sentToRunner(runOn.runner, body, mentions)
        : promptCommand(chat, body, mentions, working);
    if (!command) return;
    send(command);
    edited("", 0);
    setPaths([]);
    setRemoved((known) => [...known, ...images.map((image) => image.path)]);
  }

  function sentToRunner(runner: number, body: string, mentions: Mention[]): Command | undefined {
    if (!place.session || (!body.trim() && mentions.length === 0)) return undefined;
    return {
      area: "cloud",
      verb: "send",
      environment: chat.environment,
      session: place.session.id,
      runner,
      prompt: { chat: chat.terminal, prompt: { text: body.trim(), mentions } },
    };
  }

  function pickSuggestion(row: Suggestion) {
    const open = suggestions.suggested;
    if (!open) return;
    const value = row.kind === "skill" ? row.skill.name : mentionText(row.entry.path, row.entry.kind === "directory");
    const next = accepted(text, open.trigger, value);
    edited(next.text, next.cursor);
    requestAnimationFrame(() => field.current?.setSelectionRange(next.cursor, next.cursor));
  }

  function keyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    const open = suggestions.suggested;
    if (open) {
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        suggestions.move(event.key === "ArrowDown");
        return;
      }
      if (event.key === "Escape") {
        event.preventDefault();
        suggestions.dismiss();
        return;
      }
      const row = open.rows?.[open.selected];
      if ((event.key === "Enter" || event.key === "Tab") && row) {
        event.preventDefault();
        pickSuggestion(row);
        return;
      }
    }
    if (wide && event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      submit();
    }
  }

  async function attach(files: File[]) {
    const root = place.root;
    for (const file of files) {
      try {
        const pasted = await pastedImageOf(file);
        if (pasted) {
          send(attachImageCommand(chat, pasted));
          continue;
        }
        if (root === null) continue;
        const path = await upload(chat.environment, root, file);
        setPaths((known) => (known.includes(path) ? known : [...known, path]));
      } catch (error) {
        warn(error);
      }
    }
  }

  function paste(event: ClipboardEvent<HTMLTextAreaElement>) {
    const files = Array.from(event.clipboardData.files).filter((file) => imageFormatOf(file.name, file.type) !== undefined);
    if (files.length === 0) return;
    event.preventDefault();
    void attach(files);
  }

  function mark(choice: ModelChoice, which: ModelMark) {
    if (!settings) return;
    send({
      area: "settings",
      verb: "save",
      settings: { ...settings, model_preferences: toggledPreferences(settings.model_preferences, choice.harness, choice.id, which) },
    });
  }

  function pickModel(choice: ModelChoice) {
    if (!harness) return;
    for (const command of pickModelCommands(chat, harness, choice.harness, choice.id, newResumeId)) send(command);
  }

  const tray = settings?.beta?.composer === "tray";

  function toggleThinking() {
    const next = !thinking;
    setThinking(next);
    send(setThinkingCommand(chat, next));
  }

  const attachments = (
    <Attachments
      paths={paths}
      images={images}
      store={store}
      runtime={runtime}
      onRemovePath={(index) => setPaths((known) => known.filter((_, at) => at !== index))}
      onRemoveImage={(path) => setRemoved((known) => [...known, path])}
    />
  );
  const queued = (
    <QueuedPrompts
      queued={state?.queued ?? []}
      onSendNow={state?.queue_delivery === "anytime" ? (index) => send(sendNowCommand(chat, index)) : undefined}
      onCancel={(index) => send(unqueueCommand(chat, index))}
    />
  );
  const input = (
    <textarea
      ref={field}
      className="composer-input"
      value={text}
      rows={1}
      placeholder={PLACEHOLDER}
      onChange={(event) => edited(event.target.value, event.target.selectionStart)}
      onSelect={(event) => setCursor(event.currentTarget.selectionStart)}
      onKeyDown={keyDown}
      onPaste={paste}
      onBlur={suggestions.dismiss}
    />
  );
  const suggestionsMenu = suggestions.suggested ? (
    <SuggestionMenu suggested={suggestions.suggested} onPick={pickSuggestion} onHover={suggestions.select} />
  ) : null;
  const sendButton = <SendButton state={sendState(empty, working)} onSend={submit} onStop={() => send(interruptCommand(chat))} />;
  const primary = (
    <div className="composer-primary">
      {!tray && <AttachButton disabled={!place.canDrive} onFiles={(files) => void attach(files)} />}
      {acpOn ? (
        acp.modes && <AcpModeControl modes={acp.modes} wide={wide} onMode={(mode) => send(setAcpModeCommand(chat, mode))} />
      ) : (
        <ModeControl mode={state?.permission_mode} wide={wide} onMode={(mode) => send(setPermissionModeCommand(chat, mode))} />
      )}
      {place.canDrive && shownFacts.thinking !== null && <ThinkingControl thinking={thinking} onToggle={toggleThinking} />}
      {environment && place.session && harness && (
        <OrchestratorToggle
          environment={environment}
          session={place.session}
          terminal={chat.terminal}
          state={state}
          harness={harness}
          canDrive={place.canDrive}
          send={send}
        />
      )}
      {offered && <RunOnControl choices={choices} chosen={runOn} wide={wide} onChoose={setRunOn} />}
    </div>
  );
  const models = (
    <div className="model-controls">
      {harness && <Icon name={harnessIcon(harness)} size="xs" tone={harnessTone(harness)} />}
      {facts.account && <span className="composer-account">{facts.account}</span>}
      {harness && (
        <ModelControl
          facts={facts}
          harness={harness}
          settings={settings}
          wide={wide}
          described={described}
          canMark={place.canAdmin}
          onModel={pickModel}
          onMark={mark}
        />
      )}
      {acpOn &&
        acp.options.map((option) => (
          <AcpOptionControl
            key={option.id}
            option={option}
            wide={wide}
            onChoose={(id, value) => send(setAcpOptionCommand(chat, id, value))}
          />
        ))}
      {place.canDrive && (
        <EffortControl
          facts={shownFacts}
          wide={wide}
          onEffort={(effort) => {
            if (acpOn && acp.effort) {
              for (const pick of acpEffortPicks(acp.all, effort)) {
                send(setAcpOptionCommand(chat, pick.option, pick.value));
              }
              return;
            }
            send(setEffortCommand(chat, effort));
          }}
        />
      )}
      <UsageRing percent={facts.contextPercent} window={facts.contextWindow} />
    </div>
  );

  if (tray)
    return (
      <div className="composer tray">
        <div className="tray-shell">
          <div className="tray-card">
            {attachments}
            {queued}
            <div className="tray-field">
              {input}
              {suggestionsMenu}
            </div>
            <div className="tray-tools">
              <AttachButton disabled={!place.canDrive} onFiles={(files) => void attach(files)} />
              <span className="tray-spacer" />
              {sendButton}
            </div>
            <div className="tray-foot">
              {primary}
              {models}
            </div>
          </div>
        </div>
      </div>
    );

  return (
    <div className="composer">
      {attachments}
      {queued}
      <div className="composer-field">
        {input}
        {sendButton}
        {suggestionsMenu}
      </div>
      <div className="composer-settings">
        {primary}
        {models}
      </div>
    </div>
  );
}
