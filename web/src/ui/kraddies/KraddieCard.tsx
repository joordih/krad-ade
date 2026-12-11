import type { KraddieState } from "../../protocol/KraddieState";
import {
  cuesSummary,
  elapsedLabel,
  isAwake,
  latestRun,
  MOOD_LINE,
  moodOf,
  outcomeLabel,
  runCount,
  timeOf,
} from "../../state/kraddies";
import { Icon } from "../primitives/Icon";
import { KraddieAvatar } from "./KraddieAvatar";

const HISTORY_SHOWN = 3;

export function KraddieCard({
  kraddie,
  now,
  canDrive,
  onOpen,
  onEdit,
  onDelete,
  onRun,
  onToggle,
}: {
  kraddie: KraddieState;
  now: Date;
  canDrive: boolean;
  onOpen: () => void;
  onEdit: () => void;
  onDelete: () => void;
  onRun: () => void;
  onToggle: (awake: boolean) => void;
}) {
  const mood = moodOf(kraddie);
  const awake = isAwake(kraddie);
  const runs = [...kraddie.check_ins.runs].slice(-HISTORY_SHOWN).reverse();
  const caption = `${harnessLabel(kraddie.kraddie.harness)} · ${kraddie.automations.length} routines · ${runCount(kraddie)} runs`;
  return (
    <article className={`kraddie-card${awake ? "" : " resting"}`}>
      <button className="kraddie-card-open" onClick={onOpen} aria-label={`Visit ${kraddie.kraddie.name}`} />
      <header className="kraddie-card-head">
        <KraddieAvatar mood={mood} />
        <div className="kraddie-card-identity">
          <div className="kraddie-card-name-row">
            <h3>{kraddie.kraddie.name}</h3>
            <button
              className={`kraddie-switch${awake ? " on" : ""}`}
              role="switch"
              aria-checked={awake}
              aria-label={awake ? "Awake: its routines run" : "Resting: its routines wait"}
              disabled={!canDrive}
              onClick={() => onToggle(!awake)}
            >
              <span />
            </button>
          </div>
          <p className="kraddie-mood-line">
            <span className={`kraddie-mood-dot ${mood}`} />
            {awake ? moodLineOf(kraddie) : "Resting"}
          </p>
        </div>
      </header>
      <p className="kraddie-caption">{caption}</p>
      <div className="kraddie-history">
        {runs.length === 0 ? (
          <p className="kraddie-history-line muted">Has not run yet</p>
        ) : (
          runs.map((run) => (
            <p className="kraddie-history-line" key={run.id}>
              {timeOf(run.started).toLocaleString()} · {outcomeLabel(run.outcome)} · {elapsedLabel(timeOf(run.started), now)}
            </p>
          ))
        )}
      </div>
      <div className="kraddie-card-actions">
        <button className="kraddie-icon-button" title="Wake it up now" disabled={!canDrive} onClick={onRun}>
          <Icon name="play-circle" size="sm" />
        </button>
        <button className="kraddie-icon-button" title="Rename, or change its agent and home" disabled={!canDrive} onClick={onEdit}>
          <Icon name="settings-02" size="sm" />
        </button>
        <button className="kraddie-icon-button" title="Say goodbye to it" disabled={!canDrive} onClick={onDelete}>
          <Icon name="minus-sign" size="sm" />
        </button>
      </div>
    </article>
  );
}

function moodLineOf(kraddie: KraddieState): string {
  return MOOD_LINE[moodOf(kraddie)];
}

export function harnessLabel(harness: string): string {
  if (harness.startsWith("Acp:")) return harness.slice(4);
  const known: Record<string, string> = {
    ClaudeCode: "Claude Code",
    Codex: "Codex",
    Opencode: "opencode",
    Antigravity: "Antigravity",
    CommandCode: "Command Code",
    Gateway: "Gateway",
    Shell: "Shell",
  };
  return known[harness] ?? harness;
}

export function kraddieRunSummary(kraddie: KraddieState): string {
  const run = latestRun(kraddie);
  return run ? outcomeLabel(run.outcome) : "Not run yet";
}

export function kraddieCues(kraddie: KraddieState): string {
  const triggers = kraddie.automations.flatMap((entry) => entry.automation.triggers ?? []);
  return cuesSummary(triggers);
}
