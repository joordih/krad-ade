import { useRef, useState, useSyncExternalStore, type ClipboardEvent, type KeyboardEvent } from "react";
import type { AgentRef } from "../../../protocol/AgentRef";
import type { ChatImage } from "../../../protocol/ChatImage";
import type { ChatState } from "../../../protocol/ChatState";
import type { Command } from "../../../protocol/Command";
import type { Effort } from "../../../protocol/Effort";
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
} from "../../../state/commands/chat";
import { draftImages, draftKey, drafts } from "../../../state/drafts";
import { hasRemote } from "../../../state/git";
import { harnessIcon, harnessLabel, harnessTone, isAcpHarness } from "../../../state/harnesses";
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
import { HERE, hostLabel, runOnChoices, runOnOffered, type RunOn } from "./runOn";
import { RunOnControl } from "./RunOnControl";
import { SendButton } from "./SendButton";
import { SuggestionMenu } from "./SuggestionMenu";
import { ThinkingControl } from "./ThinkingControl";
import { accepted, mentionText, skillMessage } from "./suggestions";
import { useSuggestions, type Suggestion } from "./useSuggestions";
import { UsageRing } from "./UsageRing";
import { useMedia } from "../../shell/useWide";
import { SubagentsToggle, type SubagentsControl } from "../../workers/SubagentsToggle";

const PLACEHOLDER = "Ask anything, / for commands, @ for context...";
const COMPACT_PLACEHOLDER = "Ask anything, @ for context…";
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
  subagents,
}: {
  store: AppStore;
  runtime: RuntimeKey;
  chat: AgentRef;
  state: ChatState | undefined;
  attached: ChatImage[];
  place: ComposerPlace;
  wide: boolean;
  send: (command: Command) => Promise<boolean>;
  subagents?: SubagentsControl;
}) {
  const draftId = draftKey(runtime, chat);
  const draft = useSyncExternalStore(drafts.subscribe, () => drafts.of(draftId));
  const { text, paths } = draft;
  const [cursor, setCursor] = useState(0);
  const [runOn, setRunOn] = useState<RunOn>(HERE);
  const [thinking, setThinking] = useState(true);
  const field = useRef<HTMLTextAreaElement>(null);
  const described = useMedia(DESCRIBED_QUERY);
  const snapshot = place.view?.snapshot;
  const settings = snapshot?.settings;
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
  const images = draftImages(draft, attached);
  const empty = text.trim().length === 0 && paths.length === 0 && images.length === 0;

  function edited(next: string, at: number) {
    drafts.change(draftId, () => ({ text: next }));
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
    setCursor(0);
    void drafts.send(draftId, attached, () => send(command));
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
          await send(attachImageCommand(chat, pasted));
          continue;
        }
        if (root === null) continue;
        const path = await upload(chat.environment, root, file);
        drafts.change(draftId, (known) => ({ paths: [...new Set([...known.paths, path])] }));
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

  function pickEffort(effort: Effort) {
    if (acpOn && acp.effort) {
      for (const pick of acpEffortPicks(acp.all, effort)) send(setAcpOptionCommand(chat, pick.option, pick.value));
      return;
    }
    send(setEffortCommand(chat, effort));
  }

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
      onRemovePath={(index) => drafts.change(draftId, (known) => ({ paths: known.paths.filter((_, at) => at !== index) }))}
      onRemoveImage={(path) => drafts.change(draftId, (known) => ({ removed: [...known.removed, path] }))}
    />
  );
  const input = (
    <textarea
      ref={field}
      className="composer-input"
      value={text}
      rows={1}
      placeholder={wide ? PLACEHOLDER : COMPACT_PLACEHOLDER}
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
  const harnessControls = harness && (
    <>
      <span className="composer-harness" title={facts.account || harnessLabel(settings, harness)}>
        <Icon name={harnessIcon(harness)} size="sm" tone={harnessTone(harness)} />
        <span className="composer-harness-name">{harnessLabel(settings, harness)}</span>
        {facts.account && <span className="composer-account">{facts.account}</span>}
      </span>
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
    </>
  );
  const card = (
    <div className="composer-card">
      {attachments}
      {input}
      <div className="composer-tools">
        <AttachButton disabled={!place.canDrive} onFiles={(files) => void attach(files)} />
        <div className="composer-controls">
          {harnessControls}
          {acpOn &&
            acp.options.map((option) => (
              <AcpOptionControl
                key={option.id}
                option={option}
                wide={wide}
                onChoose={(id, value) => send(setAcpOptionCommand(chat, id, value))}
              />
            ))}
          {place.canDrive && <EffortControl facts={shownFacts} wide={wide} onEffort={pickEffort} />}
          {acpOn ? (
            acp.modes && <AcpModeControl modes={acp.modes} wide={wide} onMode={(mode) => send(setAcpModeCommand(chat, mode))} />
          ) : (
            <ModeControl mode={state?.permission_mode} wide={wide} onMode={(mode) => send(setPermissionModeCommand(chat, mode))} />
          )}
          {place.canDrive && shownFacts.thinking !== null && <ThinkingControl thinking={thinking} onToggle={toggleThinking} />}
          {subagents && <SubagentsToggle {...subagents} />}
          {offered && <RunOnControl choices={choices} chosen={runOn} wide={wide} onChoose={setRunOn} />}
        </div>
        <UsageRing percent={facts.contextPercent} window={facts.contextWindow} />
        {sendButton}
      </div>
    </div>
  );

  return (
    <div className={tray ? "composer tray" : "composer"}>
      <div className="composer-field">
        {suggestionsMenu}
        {tray ? <div className="tray-shell">{card}</div> : card}
      </div>
    </div>
  );
}
