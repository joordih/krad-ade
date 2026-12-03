import type { NoteTab } from "../../state/notes";
import { noteName } from "../../state/notes";
import { Icon } from "../primitives/Icon";
import { useWide } from "../shell/useWide";
import { NOTE_MODES, NOTE_MODE_LABELS, type NoteMode } from "./NoteEditor";

const PHONE_MODES = NOTE_MODES.filter((item) => item !== "split");
const GRAPH_LABEL = "Graph";
const INSPECTOR_LABEL = "Inspector";
const SAVE = "Save";
const SAVING = "Saving…";
const SAVED = "Saved";
const UNSAVED = "Unsaved changes";

export function NotesTabs({
  tabs,
  active,
  graphOpen,
  inspectorOpen,
  dirty,
  saving,
  canDrive,
  mode,
  onActivate,
  onClose,
  onPin,
  onMode,
  onGraph,
  onInspector,
  onSave,
}: {
  tabs: readonly NoteTab[];
  active: string | undefined;
  graphOpen: boolean;
  inspectorOpen: boolean;
  dirty: ReadonlySet<string>;
  saving: ReadonlySet<string>;
  canDrive: boolean;
  mode: NoteMode;
  onActivate: (path: string) => void;
  onClose: (path: string) => void;
  onPin: (path: string) => void;
  onMode: (mode: NoteMode) => void;
  onGraph: () => void;
  onInspector: () => void;
  onSave: () => void;
}) {
  const wide = useWide();
  const modes = wide ? NOTE_MODES : PHONE_MODES;
  const state = active === undefined ? SAVED : saving.has(active) ? SAVING : dirty.has(active) ? UNSAVED : SAVED;
  return (
    <div className="notes-tabs">
      <div className="notes-tab-strip">
        {graphOpen && (
          <span className="notes-tab active">
            <span className="notes-tab-name">
              <Icon name="flow-connection" size="sm" />
              {GRAPH_LABEL}
            </span>
            <button className="notes-tab-close" type="button" title="Close the graph" aria-label="Close the graph" onClick={onGraph}>
              <Icon name="cancel-01" size="xs" />
            </button>
          </span>
        )}
        {tabs.map((tab) => (
          <span key={tab.path} className={`notes-tab${tab.pinned ? " pinned" : ""}${tab.path === active && !graphOpen ? " active" : ""}`}>
            <button
              className="notes-tab-name"
              type="button"
              title={tab.path}
              onClick={() => onActivate(tab.path)}
              onDoubleClick={() => onPin(tab.path)}
            >
              <Icon name="note-01" size="sm" />
              {noteName(tab.path)}
              {dirty.has(tab.path) && <span className="notes-dirty">•</span>}
            </button>
            <button className="notes-tab-close" type="button" title="Close" aria-label="Close" onClick={() => onClose(tab.path)}>
              <Icon name="cancel-01" size="xs" />
            </button>
          </span>
        ))}
      </div>
      <div className="notes-tab-tools">
        {active !== undefined && !graphOpen && (
          <span className="notes-modes">
            {modes.map((item) => (
              <button
                key={item}
                className={`notes-mode${mode === item ? " active" : ""}`}
                type="button"
                aria-pressed={mode === item}
                onClick={() => onMode(item)}
              >
                {NOTE_MODE_LABELS[item]}
              </button>
            ))}
          </span>
        )}
        <button
          className={`round notes-tool${graphOpen ? " active" : ""}`}
          type="button"
          title={GRAPH_LABEL}
          aria-label={GRAPH_LABEL}
          aria-pressed={graphOpen}
          onClick={onGraph}
        >
          <Icon name="flow-connection" size="sm" />
        </button>
        {wide && (
          <button className="round notes-tool" type="button" title={INSPECTOR_LABEL} aria-label={INSPECTOR_LABEL} aria-pressed={inspectorOpen} onClick={onInspector}>
            <Icon name="layers-01" size="sm" />
          </button>
        )}
        {active !== undefined && !graphOpen && (
          <>
            <span className="notes-save-state">{state}</span>
            <button className="button notes-save" type="button" disabled={!canDrive || !dirty.has(active) || saving.has(active)} onClick={onSave}>
              {SAVE}
            </button>
          </>
        )}
      </div>
    </div>
  );
}
