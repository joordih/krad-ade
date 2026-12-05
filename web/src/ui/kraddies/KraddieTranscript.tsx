import { useEffect, useState } from "react";
import type { ChatEntry } from "../../protocol/ChatEntry";
import type { KraddieRun } from "../../protocol/KraddieRun";
import { runTranscriptCommand } from "../../state/kraddieRuns";
import { LOCAL, type AppStore } from "../../state/store";
import { chatEntryText } from "../chat/transcript/historySearch";
import { Icon } from "../primitives/Icon";

const TITLE = "Run transcript";
const LOADING = "Opening the transcript…";
const EMPTY = "No transcript was kept for this run.";
const FAILED = "This run's transcript could not be opened.";
const MORE = "Load more";
const CLOSE = "Close the transcript";

export function KraddieTranscript({
  store,
  run,
  environment,
  onClose,
}: {
  store: AppStore;
  run: KraddieRun;
  environment: string | undefined;
  onClose: () => void;
}) {
  const [entries, setEntries] = useState<ChatEntry[]>([]);
  const [next, setNext] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string>();

  useEffect(() => {
    let alive = true;
    const command = runTranscriptCommand(run, environment);
    if (!command) {
      setLoading(false);
      setError(EMPTY);
      return;
    }
    store
      .ask(LOCAL, command)
      .then((answer) => {
        if (!alive) return;
        if (answer.kind !== "transcript") throw new Error(FAILED);
        setEntries(answer.chunk.entries);
        setNext(answer.chunk.next);
      })
      .catch(() => {
        if (alive) setError(FAILED);
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, [environment, run, store]);

  useEffect(() => {
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  }, [onClose]);

  function more() {
    const command = runTranscriptCommand(run, environment, next);
    if (!command) return;
    setLoading(true);
    setError(undefined);
    store
      .ask(LOCAL, command)
      .then((answer) => {
        if (answer.kind !== "transcript") throw new Error(FAILED);
        setEntries((known) => [...known, ...answer.chunk.entries]);
        setNext(answer.chunk.next);
      })
      .catch(() => setError(FAILED))
      .finally(() => setLoading(false));
  }

  const lines = entries.map(entryText).filter(Boolean);
  return (
    <div className="kraddie-transcript-backdrop" role="presentation" onClick={onClose}>
      <section
        className="kraddie-transcript"
        role="dialog"
        aria-modal="true"
        aria-label={TITLE}
        onClick={(event) => event.stopPropagation()}
      >
        <header className="kraddie-transcript-head">
          <div>
            <h3>{TITLE}</h3>
            <p>{run.started ? new Date(run.started.secs_since_epoch * 1000).toLocaleString() : TITLE}</p>
          </div>
          <button className="kraddie-icon-button" title={CLOSE} onClick={onClose}>
            <Icon name="cancel-01" size="sm" />
          </button>
        </header>
        <div className="kraddie-transcript-body">
          {loading && entries.length === 0 ? <p className="kraddie-empty-text">{LOADING}</p> : null}
          {error && lines.length === 0 ? <p className="kraddie-empty-text">{error}</p> : null}
          {lines.map((line, index) => (
            <p className="kraddie-transcript-line" key={index}>
              {line}
            </p>
          ))}
          {next > 0 ? (
            <button className="kraddie-button" disabled={loading} onClick={more}>
              <Icon name="arrow-down-01" size="sm" /> {MORE}
            </button>
          ) : null}
        </div>
      </section>
    </div>
  );
}

function entryText(entry: ChatEntry): string {
  const text = chatEntryText(entry).trim();
  if (text) return text;
  if (!("Event" in entry) || typeof entry.Event === "string") return "";
  if ("Error" in entry.Event) return entry.Event.Error;
  if ("Tool" in entry.Event) return `Used ${entry.Event.Tool.name}`;
  if ("ToolOutput" in entry.Event) return "Tool output";
  return "";
}
