import type { Automation } from "../../protocol/Automation";
import type { AutomationKey } from "../../protocol/AutomationKey";
import type { Kraddie } from "../../protocol/Kraddie";
import type { KraddieRun } from "../../protocol/KraddieRun";
import type { KraddieState } from "../../protocol/KraddieState";
import {
  countdown,
  cuesSummary,
  elapsedLabel,
  isAwake,
  isLive,
  kraddieKey,
  latestRun,
  moodOf,
  MOOD_LINE,
  nextRunAt,
  outcomeLabel,
  runCount,
  timeOf,
} from "../../state/kraddies";
import { Icon } from "../primitives/Icon";
import { harnessLabel } from "./KraddieCard";
import { KraddieAvatar } from "./KraddieAvatar";
import { KraddieHeatmap } from "./KraddieHeatmap";
import { KraddieTransfer } from "./KraddieTransfer";

const RUNS_SHOWN = 12;

export function KraddieProfile({
  kraddie,
  now,
  environment,
  canDrive,
  onBack,
  onEdit,
  onDelete,
  onRun,
  onReset,
  onOpenChat,
  onMemory,
  onNewAutomation,
  onEditAutomation,
  onRunAutomation,
  onStopRun,
  onTranscriptRun,
  onToggleAutomation,
  onImport,
  onUseNotes,
}: {
  kraddie: KraddieState;
  now: Date;
  environment: string | undefined;
  canDrive: boolean;
  onBack: () => void;
  onEdit: () => void;
  onDelete: () => void;
  onRun: () => void;
  onReset: () => void;
  onOpenChat: () => void;
  onMemory: () => void;
  onNewAutomation: () => void;
  onEditAutomation: (key: AutomationKey) => void;
  onRunAutomation: (key: AutomationKey) => void;
  onStopRun: (run: KraddieRun) => void;
  onTranscriptRun: (run: KraddieRun) => void;
  onToggleAutomation: (key: AutomationKey, on: boolean) => void;
  onImport: (kraddie: Kraddie, automations: Automation[]) => void;
  onUseNotes: (titles: string[]) => void;
}) {
  const mood = moodOf(kraddie);
  const awake = isAwake(kraddie);
  const runs = [...kraddie.check_ins.runs].reverse();
  const last = latestRun(kraddie);
  const triggers = kraddie.automations.flatMap((entry) => entry.automation.triggers ?? []);
  const next = nextRunAt(triggers, now, last);
  const settings = kraddie.kraddie.settings;
  return (
    <section className="kraddie-profile">
      <button className="kraddie-back" onClick={onBack}>
        <Icon name="arrow-left-01" size="sm" /> All Kraddies
      </button>
      <div className="kraddie-hero">
        <KraddieAvatar mood={mood} size="lg" />
        <div className="kraddie-hero-text">
          <h2>{kraddie.kraddie.name}</h2>
          <p className="kraddie-mood-line">
            <span className={`kraddie-mood-dot ${mood}`} />
            {awake ? MOOD_LINE[mood] : "Resting"}
          </p>
          <p className="kraddie-caption">
            {harnessLabel(kraddie.kraddie.harness)} ·{" "}
            {kraddie.automations.length === 1 ? "1 routine" : `${kraddie.automations.length} routines`} ·{" "}
            {runCount(kraddie)} runs
          </p>
        </div>
      </div>
      <div className="kraddie-actions">
        <button className="kraddie-button primary" disabled={!canDrive} onClick={onRun}>
          <Icon name="play-circle" size="sm" /> Wake up
        </button>
        <button className="kraddie-button" disabled={!canDrive || !environment} onClick={onOpenChat}>
          <Icon name="bubble-chat" size="sm" /> Open chat
        </button>
        <button className="kraddie-button" disabled={!canDrive} onClick={onMemory}>
          <Icon name="book-open-01" size="sm" /> Memory
        </button>
        <button className="kraddie-button" disabled={!canDrive} onClick={onEdit}>
          <Icon name="settings-02" size="sm" /> Edit
        </button>
        <button className="kraddie-button" disabled={!canDrive} onClick={onReset}>
          <Icon name="refresh" size="sm" /> Reset conversation
        </button>
        <button className="kraddie-button destructive" disabled={!canDrive} onClick={onDelete}>
          <Icon name="minus-sign" size="sm" /> Delete
        </button>
      </div>
      <KraddieTransfer kraddie={kraddie} canDrive={canDrive} onImport={onImport} onUseNotes={onUseNotes} />
      <div className="kraddie-facts">
        <Fact label="Agent" value={harnessLabel(kraddie.kraddie.harness)} />
        <Fact label="Model" value={kraddie.kraddie.model ?? "its default model"} />
        <Fact
          label="Home"
          value={
            kraddie.kraddie.workspace
              ? `${kraddie.kraddie.workspace.environment} · ${kraddie.kraddie.workspace.repo}`
              : "No repository yet"
          }
        />
        <Fact label="Schedule" value={cuesSummary(triggers)} />
        <Fact label="Next run" value={awake ? countdown(next, now) : "Resting"} />
        <Fact
          label="Last outcome"
          value={last ? `${outcomeLabel(last.outcome)} · ${elapsedLabel(timeOf(last.started), now)}` : "Not run yet"}
        />
        <Fact label="Reach" value={`${settings?.reads.length ?? 0} shared memories`} />
        <Fact label="Digests" value={settings?.digests === "off" ? "Off" : "Automatic"} />
      </div>
      <KraddieHeatmap activity={kraddie.activity} now={now} />
      <div className="kraddie-section">
        <header className="kraddie-section-head">
          <h3>Routines</h3>
          <button className="kraddie-button" disabled={!canDrive} onClick={onNewAutomation}>
            <Icon name="add-01" size="sm" /> Compose
          </button>
        </header>
        {kraddie.automations.length === 0 ? (
          <p className="kraddie-empty-text">Hand it a standing order: a clock, an event or your say-so.</p>
        ) : (
          <ul className="kraddie-routine-list">
            {kraddie.automations.map((entry) => {
              const key: AutomationKey = { kraddie: kraddieKey(kraddie), automation: entry.automation.id };
              const latest = latestRun(entry);
              const on = entry.automation.switch === "on";
              return (
                <li className={`kraddie-routine${on ? "" : " resting"}`} key={entry.automation.id}>
                  <span className={`kraddie-mood-dot ${isLive(latest) ? "working" : "idle"}`} />
                  <button className="kraddie-routine-name" onClick={() => onEditAutomation(key)}>
                    <strong>{entry.automation.name}</strong>
                    <span>{cuesSummary(entry.automation.triggers)}</span>
                  </button>
                  <span className="kraddie-routine-last">{latest ? outcomeLabel(latest.outcome) : "No runs yet"}</span>
                  <button
                    className={`kraddie-switch${on ? " on" : ""}`}
                    role="switch"
                    aria-checked={on}
                    aria-label={`Turn ${entry.automation.name} ${on ? "off" : "on"}`}
                    disabled={!canDrive}
                    onClick={() => onToggleAutomation(key, !on)}
                  >
                    <span />
                  </button>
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
                    <button
                      className="kraddie-icon-button"
                      title="Run it now"
                      disabled={!canDrive}
                      onClick={() => onRunAutomation(key)}
                    >
                      <Icon name="play-circle" size="sm" />
                    </button>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </div>
      <div className="kraddie-section">
        <header className="kraddie-section-head">
          <h3>Logbook</h3>
        </header>
        {runs.length === 0 ? (
          <p className="kraddie-empty-text">No runs yet.</p>
        ) : (
          <ul className="kraddie-logbook">
            {runs.slice(0, RUNS_SHOWN).map((run) => (
              <li key={run.id}>
                <span>{timeOf(run.started).toLocaleString()}</span>
                <span>{wakeLabel(run.wake)}</span>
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
      </div>
    </section>
  );
}

function Fact({ label, value }: { label: string; value: string }) {
  return (
    <div className="kraddie-fact">
      <span>{label}</span>
      <strong>{value}</strong>
    </div>
  );
}

function wakeLabel(wake: { kind: string; event?: unknown }): string {
  if (wake.kind === "schedule") return "Schedule";
  if (wake.kind === "catch_up") return "Missed while closed";
  if (wake.kind === "manual") return "Run now";
  if (wake.kind === "cli") return "krad CLI";
  if (wake.kind === "rounds") return "Check-in";
  return typeof wake.event === "string" ? wake.event : wake.kind;
}
