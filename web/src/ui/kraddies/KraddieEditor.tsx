import { useState } from "react";
import type { AgentPreset } from "../../protocol/AgentPreset";
import type { EnvironmentData } from "../../protocol/EnvironmentData";
import type { Kraddie } from "../../protocol/Kraddie";
import type { KraddieState } from "../../protocol/KraddieState";
import {
  DEFAULT_COMPASS,
  kraddieKey,
  kraddieNameError,
  MAX_COMPASS_CHARS,
  nameTaken,
  newKraddie,
} from "../../state/kraddies";
import type { RuntimeView } from "../../state/runtimeView";
import { Select } from "../primitives/Select";
import { harnessLabel } from "./KraddieCard";

const DEFAULT_HARNESS: AgentPreset = "ClaudeCode";

export type KraddieEditorResult = {
  kraddie: Kraddie;
  replaced: string | null;
  compass: string;
  notes: string[];
};

export function KraddieEditor({
  editing,
  view,
  harnesses,
  environments,
  canDrive,
  onCancel,
  onSave,
}: {
  editing: KraddieState | undefined;
  view: RuntimeView | undefined;
  harnesses: readonly AgentPreset[];
  environments: readonly EnvironmentData[];
  canDrive: boolean;
  onCancel: () => void;
  onSave: (result: KraddieEditorResult) => void;
}) {
  const base = editing?.kraddie;
  const firstGroup = environments[0]?.groups[0];
  const [name, setName] = useState(base?.name ?? "");
  const [harness, setHarness] = useState<AgentPreset>(base?.harness ?? harnesses[0] ?? DEFAULT_HARNESS);
  const [model, setModel] = useState(base?.model ?? "");
  const [environment, setEnvironment] = useState(base?.workspace?.environment ?? environments[0]?.name ?? "");
  const [repo, setRepo] = useState(base?.workspace?.repo ?? firstGroup?.root ?? "");
  const [compass, setCompass] = useState(editing?.mind.compass ?? DEFAULT_COMPASS);
  const [notes, setNotes] = useState("");
  const [awake, setAwake] = useState(base?.switch !== "off");
  const [error, setError] = useState<string>();

  const groups = environments.find((known) => known.name === environment)?.groups ?? [];

  function save() {
    if (!canDrive) return;
    const problem =
      kraddieNameError(name) ??
      (nameTaken(view, name, editing ? kraddieKey(editing) : null) ? "Another Kraddie already answers to that name" : undefined);
    if (problem) {
      setError(problem);
      return;
    }
    const fallback = base ? undefined : newKraddie(name, harness);
    const kraddie: Kraddie = {
      ...(fallback ?? base!),
      name: name.trim(),
      harness,
      model: model.trim() || null,
      workspace: repo.trim() ? { environment, repo: repo.trim() } : null,
      switch: awake ? "on" : "off",
    };
    const added = notes
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean);
    onSave({ kraddie, replaced: editing ? kraddieKey(editing) : null, compass, notes: added });
  }

  return (
    <section className="kraddie-editor" aria-label={editing ? "Edit Kraddie" : "Hatch a Kraddie"}>
      <header className="kraddie-section-head">
        <h3>{editing ? "Edit Kraddie" : "Hatch a Kraddie"}</h3>
        <button className="kraddie-button" onClick={onCancel}>
          Cancel
        </button>
      </header>
      <label className="kraddie-field">
        <span>Name</span>
        <input
          value={name}
          maxLength={40}
          placeholder="What should we call it?"
          onChange={(event) => {
            setName(event.target.value);
            setError(undefined);
          }}
        />
      </label>
      <div className="kraddie-field-row">
        <label className="kraddie-field">
          <span>Agent</span>
          <Select value={harness} onChange={(event) => setHarness(event.target.value as AgentPreset)}>
            {harnesses.length === 0 ? <option value={DEFAULT_HARNESS}>{harnessLabel(DEFAULT_HARNESS)}</option> : null}
            {harnesses.map((preset) => (
              <option value={preset} key={preset}>
                {harnessLabel(preset)}
              </option>
            ))}
          </Select>
        </label>
        <label className="kraddie-field">
          <span>Model</span>
          <input
            value={model}
            placeholder="Model id, or leave empty for the agent's own pick"
            onChange={(event) => setModel(event.target.value)}
          />
        </label>
      </div>
      <div className="kraddie-field-row">
        <label className="kraddie-field">
          <span>Environment</span>
          <Select
            value={environment}
            onChange={(event) => {
              const next = event.target.value;
              setEnvironment(next);
              setRepo(environments.find((known) => known.name === next)?.groups[0]?.root ?? "");
            }}
          >
            {environments.map((known) => (
              <option value={known.name} key={known.name}>
                {known.name}
              </option>
            ))}
          </Select>
        </label>
        <label className="kraddie-field">
          <span>Repository</span>
          <Select value={repo} onChange={(event) => setRepo(event.target.value)}>
            <option value="">No repository yet</option>
            {groups.map((group) => (
              <option value={group.root} key={group.id}>
                {group.name} · {group.root}
              </option>
            ))}
          </Select>
        </label>
      </div>
      <label className="kraddie-field">
        <span>Compass and instructions</span>
        <textarea
          rows={8}
          value={compass}
          placeholder="What it should always keep in mind"
          onChange={(event) => setCompass(event.target.value)}
        />
        <small>
          {compass.length} of {MAX_COMPASS_CHARS} characters
        </small>
      </label>
      <label className="kraddie-field">
        <span>Keepsakes to add</span>
        <textarea
          rows={3}
          value={notes}
          placeholder="One short note per line; it carries them from run to run"
          onChange={(event) => setNotes(event.target.value)}
        />
      </label>
      <label className="kraddie-check">
        <input type="checkbox" checked={awake} onChange={(event) => setAwake(event.target.checked)} />
        <span>Awake: its routines run</span>
      </label>
      {error !== undefined && <p className="kraddie-error">{error}</p>}
      <div className="kraddie-editor-actions">
        <button className="kraddie-button" onClick={onCancel}>
          Cancel
        </button>
        <button className="kraddie-button primary" disabled={!canDrive} onClick={save}>
          {editing ? "Save changes" : "Hatch it"}
        </button>
      </div>
    </section>
  );
}
