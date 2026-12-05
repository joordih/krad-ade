import { useState } from "react";
import type { AutomationKey } from "../../protocol/AutomationKey";
import type { KraddieRun } from "../../protocol/KraddieRun";
import { promptDialog } from "../../state/dialogs";
import {
  countdown,
  cuesSummary,
  elapsedLabel,
  isLive,
  kraddieTally,
  latestRun,
  nextRunAt,
  outcomeLabel,
  timeOf,
  automationEntries,
  type AutomationEntry,
} from "../../state/kraddies";
import type { RuntimeView } from "../../state/runtimeView";
import { Icon } from "../primitives/Icon";
import { KraddieAvatar } from "./KraddieAvatar";
import { harnessLabel } from "./KraddieCard";

const TITLE = "Automations";
const HINT = "Hand a Kraddie a standing order. It can wake on a clock, a code host event or your say-so.";
const HISTORY_SHOWN = 8;

export function AutomationsBoard({
  view,
  now,
  canDrive,
  onCompose,
  onEdit,
  onRun,
  onStopRun,
  onTranscriptRun,
  onToggle,
  onDelete,
}: {
  view: RuntimeView | undefined;
  now: Date;
  canDrive: boolean;
  onCompose: () => void;
  onEdit: (key: AutomationKey) => void;
  onRun: (key: AutomationKey, prompt: string | null) => void;
  onStopRun: (run: KraddieRun) => void;
  onTranscriptRun: (run: KraddieRun) => void;
  onToggle: (key: AutomationKey, on: boolean) => void;
  onDelete: (key: AutomationKey) => void;
}) {
  const [filter, setFilter] = useState("");
  const all = automationEntries(view);
  const tally = kraddieTally(all);
  const entries = all.filter((entry) => matches(entry, filter));
  return (
    <section className="automations-board">
      <header className="kraddies-head">
        <div className="kraddies-head-text">
          <h2>{TITLE}</h2>
          <p>{HINT}</p>
        </div>
        <button className="kraddie-button primary" disabled={!canDrive} onClick={onCompose}>
          <Icon name="add-01" size="sm" /> Compose
        </button>
      </header>
      <div className="automations-tally">
        <span>
          <strong>{tally.onDuty}</strong> on duty
        </span>
        <span>
          <strong>{tally.resting}</strong> resting
        </span>
        {tally.running > 0 && (
          <span className="running">
            <strong>{tally.running}</strong> running now
          </span>
        )}
      </div>
      <input
        className="kraddie-search"
        value={filter}
        placeholder="Search by name, Kraddie or cue"
        onChange={(event) => setFilter(event.target.value)}
      />
      {all.length === 0 ? (
        <div className="kraddie-empty">
          <p className="kraddie-empty-title">The roster is empty</p>
          <p className="kraddie-empty-text">{HINT}</p>
        </div>
      ) : entries.length === 0 ? (
        <div className="kraddie-empty">
          <p className="kraddie-empty-title">Nobody answers to that</p>
          <p className="kraddie-empty-text">Try part of a name, a Kraddie or words like weekdays or pipeline.</p>
        </div>
      ) : (
        <div className="automations-grid">
          {entries.map((entry) => (
            <AutomationCard
              entry={entry}
              now={now}
              canDrive={canDrive}
              key={`${entry.key.kraddie}/${entry.key.automation}`}
              onEdit={() => onEdit(entry.key)}
              onRun={() => runWithPrompt(entry, onRun)}
              onStopRun={onStopRun}
              onTranscriptRun={onTranscriptRun}
              onToggle={(on) => onToggle(entry.key, on)}
              onDelete={() => onDelete(entry.key)}
            />
          ))}
        </div>
      )}
    </section>
  );
}

async function runWithPrompt(entry: AutomationEntry, onRun: (key: AutomationKey, prompt: string | null) => void) {
  const prompt = await promptDialog({
    title: `Run ${entry.state.automation.name}`,
    detail: "You can add a line to steer this one run. Leave it empty to run it as written.",
    confirmLabel: "Run it",
    placeholder: "Optional prompt",
  });
  if (prompt === null) return;
  onRun(entry.key, prompt.trim() || null);
}

function matches(entry: AutomationEntry, filter: string): boolean {
  const needle = filter.trim().toLowerCase();
  if (!needle) return true;
  const text = [
    entry.state.automation.name,
    entry.kraddie.kraddie.name,
    cuesSummary(entry.state.automation.triggers),
  ]
    .join(" ")
    .toLowerCase();
  return text.includes(needle);
}

function AutomationCard({
  entry,
  now,
  canDrive,
  onEdit,
  onRun,
  onStopRun,
  onTranscriptRun,
  onToggle,
  onDelete,
}: {
  entry: AutomationEntry;
  now: Date;
  canDrive: boolean;
  onEdit: () => void;
  onRun: () => void;
  onStopRun: (run: KraddieRun) => void;
  onTranscriptRun: (run: KraddieRun) => void;
  onToggle: (on: boolean) => void;
  onDelete: () => void;
}) {
  const automation = entry.state.automation;
  const latest = latestRun(entry.state);
  const on = automation.switch === "on" && entry.kraddie.kraddie.switch === "on";
  const next = on ? nextRunAt(automation.triggers, now, latest) : undefined;
  const nextText = automation.switch === "off" ? "Resting" : entry.kraddie.kraddie.switch === "off" ? "Its Kraddie is resting" : countdown(next, now);
  const mood = isLive(latest) ? "working" : latest?.outcome.kind === "failed" ? "error" : "idle";
  return (
    <article className={`automation-card${on ? "" : " resting"}`}>
      <header className="automation-card-head">
        <KraddieAvatar mood={mood} size="sm" />
        <button className="automation-card-name" onClick={onEdit}>
          <strong>{automation.name}</strong>
          <span>kept by {entry.kraddie.kraddie.name}</span>
        </button>
        <button
          className={`kraddie-switch${on ? " on" : ""}`}
          role="switch"
          aria-checked={on}
          aria-label={on ? "On duty: let it rest" : "Resting: put it on duty"}
          disabled={!canDrive}
          onClick={() => onToggle(!on)}
        >
          <span />
        </button>
      </header>
      <p className="automation-cue">
        <Icon name="repeat" size="xs" /> {cuesSummary(automation.triggers)}
      </p>
      <footer className="automation-footer">
        <span className={`kraddie-mood-dot ${mood}`} />
        <span className="automation-last">
          {latest ? `${outcomeLabel(latest.outcome)} · ${elapsedLabel(timeOf(latest.started), now)}` : "No runs yet"}
        </span>
        <span className="automation-next">{nextText}</span>
        {isLive(latest) ? (
          <button
            className="kraddie-icon-button"
            title="Stop this run"
            disabled={!canDrive || !latest}
            onClick={() => latest && onStopRun(latest)}
          >
            <Icon name="stop-circle" size="sm" />
          </button>
        ) : (
          <button className="kraddie-icon-button" title="Run it now" disabled={!canDrive} onClick={onRun}>
            <Icon name="play-circle" size="sm" />
          </button>
        )}
      </footer>
      <details className="automation-details">
        <summary>
          {entry.state.history.runs.length} runs · {harnessLabel(automation.harness ?? entry.kraddie.kraddie.harness)}
        </summary>
        {entry.state.history.runs.length === 0 ? (
          <p className="kraddie-empty-text">No runs yet.</p>
        ) : (
          <ul className="kraddie-logbook">
            {entry.state.history.runs
              .slice(-HISTORY_SHOWN)
              .reverse()
              .map((run) => (
                <li key={run.id}>
                  <span>{timeOf(run.started).toLocaleString()}</span>
                  <span>{outcomeLabel(run.outcome)}</span>
                  <button
                    className="kraddie-icon-button"
                    title="Open this run's transcript"
                    disabled={!canDrive || !run.resume}
                    onClick={() => onTranscriptRun(run)}
                  >
                    <Icon name="note-01" size="sm" />
                  </button>
                </li>
              ))}
          </ul>
        )}
        <button className="kraddie-button destructive" disabled={!canDrive} onClick={onDelete}>
          <Icon name="minus-sign" size="sm" /> Delete automation
        </button>
      </details>
    </article>
  );
}
