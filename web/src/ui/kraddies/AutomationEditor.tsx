import { useState } from "react";
import type { AgentPreset } from "../../protocol/AgentPreset";
import type { AppTrigger } from "../../protocol/AppTrigger";
import type { Automation } from "../../protocol/Automation";
import type { AutomationKey } from "../../protocol/AutomationKey";
import type { CatchUp } from "../../protocol/CatchUp";
import type { CodeHost } from "../../protocol/CodeHost";
import type { CodeHostTrigger } from "../../protocol/CodeHostTrigger";
import type { KraddieState } from "../../protocol/KraddieState";
import type { Trigger } from "../../protocol/Trigger";
import { newAutomation, nextAutomationId } from "../../state/kraddies";
import { Select } from "../primitives/Select";
import { harnessLabel } from "./KraddieCard";

const APP_EVENTS: ReadonlyArray<{ id: AppTrigger; label: string }> = [
  { id: "agent_finished", label: "When an agent wraps up" },
  { id: "agent_waiting", label: "When an agent is waiting on you" },
  { id: "git_changed", label: "When files in the repository change" },
  { id: "worktree_created", label: "When a worktree appears" },
  { id: "worktree_removed", label: "When a worktree goes away" },
  { id: "variants_finished", label: "When a variants race ends" },
];

const HOST_EVENTS: ReadonlyArray<{ host: CodeHost; event: CodeHostTrigger; label: string }> = [
  { host: "Github", event: "request_opened", label: "When a pull request opens" },
  { host: "Github", event: "ci_failed", label: "When GitHub checks turn red" },
  { host: "Github", event: "ci_passed", label: "When GitHub checks turn green" },
  { host: "Gitlab", event: "request_opened", label: "When a merge request opens" },
  { host: "Gitlab", event: "ci_failed", label: "When a GitLab pipeline turns red" },
  { host: "Gitlab", event: "ci_passed", label: "When a GitLab pipeline turns green" },
];

const CATCH_UPS: ReadonlyArray<{ id: CatchUp; label: string }> = [
  { id: "off", label: "Do not catch up" },
  { id: "quarter_hour", label: "Catch up within 15 minutes" },
  { id: "hour", label: "Catch up within an hour" },
  { id: "six_hours", label: "Catch up within six hours" },
  { id: "day", label: "Catch up within a day" },
];

const DAYS = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"] as const;

export type AutomationEditorResult = {
  kraddie: string;
  automation: Automation;
  previous: AutomationKey | null;
};

export function AutomationEditor({
  editing,
  kraddies,
  harnesses,
  canDrive,
  onCancel,
  onSave,
}: {
  editing: { key: AutomationKey; automation: Automation } | undefined;
  kraddies: readonly KraddieState[];
  harnesses: readonly AgentPreset[];
  canDrive: boolean;
  onCancel: () => void;
  onSave: (result: AutomationEditorResult) => void;
}) {
  const base = editing?.automation;
  const initialOwner = editing?.key.kraddie ?? kraddies[0]?.key ?? kraddies[0]?.kraddie.name ?? "";
  const [owner, setOwner] = useState(initialOwner);
  const [name, setName] = useState(base?.name ?? "");
  const [instructions, setInstructions] = useState(base?.instructions ?? "");
  const [on, setOn] = useState(base?.switch !== "off");
  const [manual, setManual] = useState(base ? base.triggers?.some((trigger) => trigger.kind === "manual") ?? false : true);
  const schedule = base?.triggers?.find((trigger) => trigger.kind === "schedule");
  const [scheduled, setScheduled] = useState(schedule !== undefined);
  const [scheduleKind, setScheduleKind] = useState<"every" | "at">(schedule?.kind === "schedule" ? schedule.schedule.kind : "every");
  const [minutes, setMinutes] = useState(schedule?.kind === "schedule" && schedule.schedule.kind === "every" ? schedule.schedule.minutes : 30);
  const [time, setTime] = useState(schedule?.kind === "schedule" && schedule.schedule.kind === "at" ? schedule.schedule.time : "09:00");
  const [days, setDays] = useState<string[]>(schedule?.kind === "schedule" && schedule.schedule.kind === "at" ? [...schedule.schedule.days] : ["mon", "tue", "wed", "thu", "fri"]);
  const [apps, setApps] = useState<AppTrigger[]>(base?.triggers?.flatMap((trigger) => (trigger.kind === "app" ? [trigger.event] : [])) ?? []);
  const hostKeys = new Set(
    base?.triggers?.flatMap((trigger) => (trigger.kind === "code_host" ? [`${trigger.host}/${trigger.event}`] : [])) ?? [],
  );
  const [hosts, setHosts] = useState<string[]>(Array.from(hostKeys));
  const [catchUp, setCatchUp] = useState<CatchUp>(base?.catch_up ?? "off");
  const [workingCopy, setWorkingCopy] = useState(base?.session.working_copy ?? "this_repo");
  const [conversation, setConversation] = useState(base?.session.conversation ?? "start_fresh");
  const [harness, setHarness] = useState<string>(base?.harness ?? "default");
  const [model, setModel] = useState(base?.model ?? "");
  const [error, setError] = useState<string>();

  function toggle<T>(list: T[], value: T): T[] {
    return list.includes(value) ? list.filter((known) => known !== value) : [...list, value];
  }

  function save() {
    if (!canDrive) return;
    if (!owner) {
      setError("Pick a Kraddie to keep it");
      return;
    }
    if (!name.trim()) {
      setError("Name this automation");
      return;
    }
    if (!instructions.trim()) {
      setError("Describe the job in plain words");
      return;
    }
    if (scheduled && scheduleKind === "at" && days.length === 0) {
      setError("Pick at least one weekday");
      return;
    }
    const triggers: Trigger[] = [];
    if (manual) triggers.push({ kind: "manual" });
    if (scheduled) {
      triggers.push(
        scheduleKind === "every"
          ? { kind: "schedule", schedule: { kind: "every", minutes: Math.max(1, minutes) } }
          : { kind: "schedule", schedule: { kind: "at", time, days } },
      );
    }
    for (const event of apps) triggers.push({ kind: "app", event });
    for (const key of hosts) {
      const [host, event] = key.split("/") as [CodeHost, CodeHostTrigger];
      triggers.push({ kind: "code_host", host, event });
    }
    if (triggers.length === 0) triggers.push({ kind: "manual" });
    const kraddie = kraddies.find((known) => (known.key ?? known.kraddie.name) === owner);
    const id = base?.id ?? (kraddie ? nextAutomationId(kraddie) : 1);
    const automation: Automation = {
      ...(base ?? newAutomation(id, name)),
      id,
      name: name.trim(),
      switch: on ? "on" : "off",
      triggers,
      instructions: instructions.trim(),
      harness: harness === "default" ? null : (harness as AgentPreset),
      model: model.trim() || null,
      catch_up: catchUp,
      session: { ...(base?.session ?? { group: null }), working_copy: workingCopy, conversation },
    };
    onSave({ kraddie: owner, automation, previous: editing?.key ?? null });
  }

  return (
    <section className="kraddie-editor" aria-label={editing ? "Edit automation" : "Compose an automation"}>
      <header className="kraddie-section-head">
        <h3>{editing ? "Edit automation" : "Compose an automation"}</h3>
        <button className="kraddie-button" onClick={onCancel}>
          Cancel
        </button>
      </header>
      <div className="kraddie-field-row">
        <label className="kraddie-field">
          <span>Name</span>
          <input value={name} placeholder="Name this automation" onChange={(event) => setName(event.target.value)} />
        </label>
        <label className="kraddie-field">
          <span>Kept by</span>
          <Select value={owner} onChange={(event) => setOwner(event.target.value)}>
            {kraddies.map((known) => (
              <option value={known.key ?? known.kraddie.name} key={known.key ?? known.kraddie.name}>
                {known.kraddie.name}
              </option>
            ))}
          </Select>
        </label>
      </div>
      <label className="kraddie-field">
        <span>Brief</span>
        <textarea
          rows={5}
          value={instructions}
          placeholder="Describe the job in plain words, the way you would brief a teammate..."
          onChange={(event) => setInstructions(event.target.value)}
        />
      </label>
      <fieldset className="kraddie-field">
        <legend>Cues</legend>
        <label className="kraddie-check">
          <input type="checkbox" checked={manual} onChange={(event) => setManual(event.target.checked)} />
          <span>Only when you ask</span>
        </label>
        <label className="kraddie-check">
          <input type="checkbox" checked={scheduled} onChange={(event) => setScheduled(event.target.checked)} />
          <span>On the clock</span>
        </label>
        {scheduled && (
          <div className="kraddie-schedule">
            <Select value={scheduleKind} onChange={(event) => setScheduleKind(event.target.value as "every" | "at")}>
              <option value="every">Every so often</option>
              <option value="at">At a time</option>
            </Select>
            {scheduleKind === "every" ? (
              <Select value={minutes} onChange={(event) => setMinutes(Number(event.target.value))}>
                <option value={15}>Every 15 minutes</option>
                <option value={30}>Every 30 minutes</option>
                <option value={60}>Every hour</option>
                <option value={360}>Every 6 hours</option>
              </Select>
            ) : (
              <>
                <input type="time" value={time} onChange={(event) => setTime(event.target.value)} />
                <div className="kraddie-days">
                  {DAYS.map((day) => (
                    <label className="kraddie-check" key={day}>
                      <input
                        type="checkbox"
                        checked={days.includes(day)}
                        onChange={() => setDays((known) => toggle(known, day))}
                      />
                      <span>{day}</span>
                    </label>
                  ))}
                </div>
              </>
            )}
          </div>
        )}
        {APP_EVENTS.map((event) => (
          <label className="kraddie-check" key={event.id}>
            <input
              type="checkbox"
              checked={apps.includes(event.id)}
              onChange={() => setApps((known) => toggle(known, event.id))}
            />
            <span>{event.label}</span>
          </label>
        ))}
        {HOST_EVENTS.map((event) => {
          const key = `${event.host}/${event.event}`;
          return (
            <label className="kraddie-check" key={key}>
              <input type="checkbox" checked={hosts.includes(key)} onChange={() => setHosts((known) => toggle(known, key))} />
              <span>{event.label}</span>
            </label>
          );
        })}
      </fieldset>
      <div className="kraddie-field-row">
        <label className="kraddie-field">
          <span>Runs as</span>
          <Select value={harness} onChange={(event) => setHarness(event.target.value)}>
            <option value="default">The Kraddie's agent</option>
            {harnesses.map((preset) => (
              <option value={preset} key={preset}>
                {harnessLabel(preset)}
              </option>
            ))}
          </Select>
        </label>
        <label className="kraddie-field">
          <span>Model</span>
          <input value={model} placeholder="Its default model" onChange={(event) => setModel(event.target.value)} />
        </label>
      </div>
      <div className="kraddie-field-row">
        <label className="kraddie-field">
          <span>Working copy</span>
          <Select value={workingCopy} onChange={(event) => setWorkingCopy(event.target.value as typeof workingCopy)}>
            <option value="this_repo">This repository</option>
            <option value="fresh_worktree">A fresh worktree</option>
          </Select>
        </label>
        <label className="kraddie-field">
          <span>Conversation</span>
          <Select value={conversation} onChange={(event) => setConversation(event.target.value as typeof conversation)}>
            <option value="start_fresh">Start fresh</option>
            <option value="continue_last">Continue the last one</option>
          </Select>
        </label>
      </div>
      <label className="kraddie-field">
        <span>Catch up after the app was closed</span>
        <Select value={catchUp} onChange={(event) => setCatchUp(event.target.value as CatchUp)}>
          {CATCH_UPS.map((choice) => (
            <option value={choice.id} key={choice.id}>
              {choice.label}
            </option>
          ))}
        </Select>
      </label>
      <label className="kraddie-check">
        <input type="checkbox" checked={on} onChange={(event) => setOn(event.target.checked)} />
        <span>On duty: its cues wake it</span>
      </label>
      {error !== undefined && <p className="kraddie-error">{error}</p>}
      <div className="kraddie-editor-actions">
        <button className="kraddie-button" onClick={onCancel}>
          Cancel
        </button>
        <button className="kraddie-button primary" disabled={!canDrive} onClick={save}>
          {editing ? "Save changes" : "Launch it"}
        </button>
      </div>
    </section>
  );
}
