import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { FileOpening } from "../../protocol/FileOpening";
import { shortcutHint } from "../../state/keymap";
import {
  clamped,
  groupEntries,
  moved,
  paletteEntries,
  parsePaletteQuery,
  readRecent,
  rememberRecent,
  resetPalette,
  typed,
  withRecents,
  writeRecent,
  type PaletteCommand,
  type PaletteEntry,
  type PaletteScope,
  type PaletteState,
} from "../../state/palette";
import type { SessionPlace } from "../../state/sessions";
import type { AppState } from "../../state/store";
import { Icon } from "../primitives/Icon";

export type PaletteMode = "all" | "sessions" | "files";

const ALL_PLACEHOLDER = "Search files, commands, sessions and open tabs…";
const FILES_PLACEHOLDER = "Search files by name or path…";
const EMPTY_PLACEHOLDER = "Search commands, sessions and open tabs…";

const SCOPE_PLACEHOLDER: Record<PaletteScope, string> = {
  all: ALL_PLACEHOLDER,
  commands: "Search commands…",
  sessions: "Search sessions and open tabs…",
  files: FILES_PLACEHOLDER,
};

const NO_GROUP = "Select a session with a group folder to search files.";

export function CommandPalette({
  open,
  mode,
  state,
  selected,
  mac,
  files,
  root,
  indexing,
  fileProblem,
  onClose,
  onOpen,
  onCommand,
  onFile,
}: {
  open: boolean;
  mode: PaletteMode;
  state: AppState;
  selected: SessionPlace | undefined;
  mac: boolean;
  files: readonly string[];
  root: string;
  indexing: boolean;
  fileProblem?: string;
  onClose: () => void;
  onOpen: (place: SessionPlace | undefined, terminal?: number) => void;
  onCommand: (command: PaletteCommand) => void;
  onFile: (path: string, opening: FileOpening) => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const [palette, setPalette] = useState<PaletteState>(() => resetPalette());
  const [recent, setRecent] = useState<string[]>(readRecent);

  const hints = useMemo<Partial<Record<PaletteCommand, string>>>(
    () => ({
      "new-session": shortcutHint("new-session", mac),
      "next-attention": shortcutHint("next-attention", mac),
      "toggle-panel": shortcutHint("toggle-panel", mac),
      review: shortcutHint("review", mac),
      archive: shortcutHint("archive", mac),
      notes: shortcutHint("notes", mac),
      cloud: shortcutHint("cloud", mac),
      variants: shortcutHint("variants", mac),
      kraddies: shortcutHint("kraddies", mac),
      settings: shortcutHint("settings", mac),
      "attention-inbox": shortcutHint("attention-inbox", mac),
      "find-in-files": shortcutHint("find-in-files", mac),
      "toggle-activity": shortcutHint("toggle-activity", mac),
      "split-pane": shortcutHint("split-pane", mac),
      "new-chat": shortcutHint("new-chat", mac),
      "text-larger": shortcutHint("text-larger", mac),
      "text-smaller": shortcutHint("text-smaller", mac),
      "text-reset": shortcutHint("text-reset", mac),
      "navigate-back": shortcutHint("navigate-back", mac),
      "navigate-forward": shortcutHint("navigate-forward", mac),
    }),
    [mac],
  );

  const entries = useMemo(
    () => paletteEntries(state, selected, hints, files, root),
    [state, selected, hints, files, root],
  );
  const parsed = useMemo(
    () => parsePaletteQuery(palette.query, mode),
    [palette.query, mode],
  );
  const visible = useMemo(
    () => (parsed.scope === "all" && !parsed.query.trim() ? withRecents(entries, recent) : entries),
    [entries, parsed, recent],
  );
  const groups = useMemo(() => groupEntries(visible, parsed.query, parsed.scope), [visible, parsed]);
  const rows = useMemo(() => groups.flatMap((group) => group.items), [groups]);
  const fileScope = parsed.scope === "files";
  const placeholder = parsed.explicit || mode === "sessions" ? SCOPE_PLACEHOLDER[parsed.scope] : mode === "files" ? FILES_PLACEHOLDER : EMPTY_PLACEHOLDER;

  useEffect(() => {
    if (!open) return;
    setPalette(resetPalette());
    setRecent(readRecent());
    input.current?.focus();
  }, [open, mode]);

  useEffect(() => {
    setPalette((current) => clamped(current, rows.length));
  }, [rows.length]);

  useEffect(() => {
    if (!open) return;
    document.getElementById(`krad-palette-row-${palette.active}`)?.scrollIntoView({ block: "nearest" });
  }, [open, palette.active]);

  if (!open) return null;

  function choose(entry: PaletteEntry | undefined, pinned = false) {
    if (!entry) return;
    const nextRecent = rememberRecent(recent, entry.id);
    writeRecent(nextRecent);
    setRecent(nextRecent);
    onClose();
    const action = entry.action;
    if (action.kind === "command") {
      onCommand(action.command);
      return;
    }
    if (action.kind === "session") {
      onOpen({ runtime: action.runtime, environment: action.environment, session: action.session });
      return;
    }
    if (action.kind === "tab") {
      onOpen({ runtime: action.runtime, environment: action.environment, session: action.session }, action.terminal);
      return;
    }
    onFile(action.path, pinned ? "pinned" : "preview");
  }

  const emptyText =
    fileProblem ??
    (indexing ? "Finding files…" : fileScope && !root ? NO_GROUP : `Nothing matches “${parsed.query}”.`);

  return createPortal(
    <div className="palette-layer">
      <button className="palette-scrim" aria-label="Close command palette" onClick={onClose} />
      <div
        className="palette"
        role="dialog"
        aria-modal="true"
        aria-label={mode === "files" ? "Quick open" : "Command palette"}
        onKeyDown={(event) => {
          if (event.key === "ArrowDown") {
            event.preventDefault();
            setPalette((current) => moved(current, 1, rows.length));
          } else if (event.key === "ArrowUp") {
            event.preventDefault();
            setPalette((current) => moved(current, -1, rows.length));
          } else if (event.key === "Enter" && !event.nativeEvent.isComposing) {
            event.preventDefault();
            choose(rows[palette.active], event.metaKey || event.altKey);
          } else if (event.key === "Escape") {
            event.preventDefault();
            onClose();
          }
        }}
      >
        <div className="palette-search">
          <Icon name="search-01" size="sm" tone="muted" />
          <input
            ref={input}
            className="palette-input"
            value={palette.query}
            role="combobox"
            aria-expanded="true"
            aria-controls="krad-palette-list"
            aria-autocomplete="list"
            aria-activedescendant={rows[palette.active] ? `krad-palette-row-${palette.active}` : undefined}
            placeholder={placeholder}
            onChange={(event) => setPalette((current) => typed(current, event.target.value))}
          />
          {palette.query.length > 0 && (
            <button
              className="palette-clear"
              aria-label="Clear search"
              onClick={() => {
                setPalette((current) => typed(current, ""));
                input.current?.focus();
              }}
            >
              <Icon name="cancel-01" size="xs" />
            </button>
          )}
        </div>
        <div className="palette-scroll" id="krad-palette-list" role="listbox" aria-label="Results">
          {rows.length === 0 ? (
            <p className="palette-empty">{emptyText}</p>
          ) : (
            groups.map((group) => (
              <div key={group.section} className="palette-group" role="group" aria-label={group.label}>
                <div className="palette-section">{group.label}</div>
                {group.items.map((entry) => {
                  const index = rows.indexOf(entry);
                  return (
                    <button
                      key={entry.id}
                      id={`krad-palette-row-${index}`}
                      className={`palette-row ${index === palette.active ? "active" : ""}`}
                      role="option"
                      aria-selected={index === palette.active}
                      onMouseEnter={() => setPalette((current) => ({ ...current, active: index }))}
                      onClick={(event) => choose(entry, event.metaKey || event.altKey)}
                    >
                      <Icon name={entry.icon} size="sm" tone="muted" />
                      <span className="palette-row-text">
                        <span className="palette-row-title">{entry.title}</span>
                        {entry.subtitle && <span className="palette-row-subtitle">{entry.subtitle}</span>}
                      </span>
                      {entry.hint && <kbd className="palette-key">{entry.hint}</kbd>}
                    </button>
                  );
                })}
              </div>
            ))
          )}
        </div>
        <div className="palette-footer">
          <span className="palette-foot">
            <span className="palette-foot-key">↑↓</span> navigate
          </span>
          <span className="palette-foot">
            <span className="palette-foot-key">↵</span> {fileScope ? "preview" : "run"}
          </span>
          {fileScope && (
            <span className="palette-foot">
              <span className="palette-foot-key">{mac ? "⌘↵" : "Alt↵"}</span> pin
            </span>
          )}
          <span className="palette-foot">
            <span className="palette-foot-key">esc</span> close
          </span>
        </div>
      </div>
    </div>,
    document.body,
  );
}
