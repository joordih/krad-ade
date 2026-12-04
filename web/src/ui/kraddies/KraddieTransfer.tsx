import { useRef, useState } from "react";
import type { Automation } from "../../protocol/Automation";
import type { Kraddie } from "../../protocol/Kraddie";
import type { KraddieState } from "../../protocol/KraddieState";
import { kraddieFileName, kraddieFileText, readKraddieFile } from "../../state/kraddieFile";
import { MAX_USE_NOTES, useNoteTitles } from "../../state/kraddieNotes";
import { Icon } from "../primitives/Icon";

const EXPORT = "Export";
const IMPORT = "Import";
const USE_NOTES = "Use these notes";
const NOTES_HINT = "One note title per line. It can reach these when a run needs them.";
const FILE_FAILED = "That file could not be read.";

export function KraddieTransfer({
  kraddie,
  canDrive,
  onImport,
  onUseNotes,
}: {
  kraddie: KraddieState;
  canDrive: boolean;
  onImport: (kraddie: Kraddie, automations: Automation[]) => void;
  onUseNotes: (titles: string[]) => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const [notes, setNotes] = useState("");
  const [error, setError] = useState<string>();
  const titles = useNoteTitles(notes);

  function exportFile() {
    const text = kraddieFileText(
      kraddie.kraddie,
      kraddie.automations.map((entry) => entry.automation),
    );
    const url = URL.createObjectURL(new Blob([text], { type: "application/json" }));
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = kraddieFileName(kraddie.kraddie.name);
    anchor.click();
    URL.revokeObjectURL(url);
  }

  async function importFile(file: File | undefined) {
    if (!file) return;
    setError(undefined);
    const read = readKraddieFile(await file.text());
    if (!read.ok) {
      setError(read.error);
      return;
    }
    onImport(read.kraddie, read.automations);
  }

  return (
    <div className="kraddie-transfer">
      <div className="kraddie-actions">
        <button className="kraddie-button" disabled={!canDrive} onClick={exportFile}>
          <Icon name="file-01" size="sm" /> {EXPORT}
        </button>
        <button className="kraddie-button" disabled={!canDrive} onClick={() => input.current?.click()}>
          <Icon name="file-01" size="sm" /> {IMPORT}
        </button>
        <input
          ref={input}
          className="hidden-input"
          type="file"
          accept=".kraddie,application/json"
          onChange={(event) => {
            void importFile(event.target.files?.[0]);
            event.target.value = "";
          }}
        />
      </div>
      {error ? <p className="kraddie-error">{error || FILE_FAILED}</p> : null}
      <details className="kraddie-use-notes">
        <summary>
          <Icon name="note-01" size="sm" /> {USE_NOTES}
        </summary>
        <p className="kraddie-empty-text">{NOTES_HINT}</p>
        <textarea
          rows={3}
          value={notes}
          placeholder="One note title per line"
          disabled={!canDrive}
          onChange={(event) => setNotes(event.target.value)}
        />
        <button
          className="kraddie-button"
          disabled={!canDrive || titles.length === 0}
          onClick={() => {
            onUseNotes(titles);
            setNotes("");
          }}
        >
          <Icon name="note-01" size="sm" /> {USE_NOTES} ({titles.length}/{MAX_USE_NOTES})
        </button>
      </details>
    </div>
  );
}
