import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { shortcutHint } from "../../state/keymap";
import {
  clamped,
  groupEntries,
  moved,
  paletteEntries,
  resetPalette,
  typed,
  type PaletteCommand,
  type PaletteEntry,
  type PaletteState,
} from "../../state/palette";
import type { SessionPlace } from "../../state/sessions";
import type { AppState } from "../../state/store";
import { Icon } from "../primitives/Icon";

const PLACEHOLDER = "Search commands, sessions and open tabs…";

export function CommandPalette({
  open,
  state,
  selected,
  mac,
  onClose,
  onOpen,
  onJump,
  onNewSession,
  onTogglePanel,
  onReview,
  onArchive,
  onToggleUsage,
  onHealth,
  onCloud,
  onVariants,
}: {
  open: boolean;
  state: AppState;
  selected: SessionPlace | undefined;
  mac: boolean;
  onClose: () => void;
  onOpen: (place: SessionPlace | undefined, terminal?: number) => void;
  onJump: () => void;
  onNewSession: () => void;
  onTogglePanel: () => void;
  onReview: () => void;
  onArchive: () => void;
  onToggleUsage: () => void;
  onHealth: () => void;
  onCloud: () => void;
  onVariants: () => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const [palette, setPalette] = useState<PaletteState>(() => resetPalette());

  const hints = useMemo<Partial<Record<PaletteCommand, string>>>(
    () => ({
      "new-session": shortcutHint("new-session", mac),
      "next-attention": shortcutHint("next-attention", mac),
      "toggle-panel": shortcutHint("toggle-panel", mac),
    }),
    [mac],
  );

  const entries = useMemo(() => paletteEntries(state, selected, hints), [state, selected, hints]);
  const groups = useMemo(() => groupEntries(entries, palette.query), [entries, palette.query]);
  const rows = useMemo(() => groups.flatMap((group) => group.items), [groups]);

  useEffect(() => {
    if (!open) return;
    setPalette(resetPalette());
    input.current?.focus();
  }, [open]);

  useEffect(() => {
    setPalette((current) => clamped(current, rows.length));
  }, [rows.length]);

  useEffect(() => {
    if (!open) return;
    document.getElementById(`krad-palette-row-${palette.active}`)?.scrollIntoView({ block: "nearest" });
  }, [open, palette.active]);

  if (!open) return null;

  function choose(entry: PaletteEntry | undefined) {
    if (!entry) return;
    onClose();
    const action = entry.action;
    if (action.kind === "command") {
      if (action.command === "new-session") onNewSession();
      if (action.command === "next-attention") onJump();
      if (action.command === "toggle-panel") onTogglePanel();
      if (action.command === "review") onReview();
      if (action.command === "archive") onArchive();
      if (action.command === "toggle-usage") onToggleUsage();
      if (action.command === "harness-health") onHealth();
      if (action.command === "cloud") onCloud();
      if (action.command === "variants") onVariants();
      return;
    }
    if (action.kind === "session") {
      onOpen({ runtime: action.runtime, environment: action.environment, session: action.session });
      return;
    }
    onOpen({ runtime: action.runtime, environment: action.environment, session: action.session }, action.terminal);
  }

  return createPortal(
    <div className="palette-layer">
      <button className="palette-scrim" aria-label="Close command palette" onClick={onClose} />
      <div
        className="palette"
        role="dialog"
        aria-modal="true"
        aria-label="Command palette"
        onKeyDown={(event) => {
          if (event.key === "ArrowDown") {
            event.preventDefault();
            setPalette((current) => moved(current, 1, rows.length));
          } else if (event.key === "ArrowUp") {
            event.preventDefault();
            setPalette((current) => moved(current, -1, rows.length));
          } else if (event.key === "Enter" && !event.nativeEvent.isComposing) {
            event.preventDefault();
            choose(rows[palette.active]);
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
            placeholder={PLACEHOLDER}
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
            <p className="palette-empty">Nothing matches “{palette.query}”.</p>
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
                      onClick={() => choose(entry)}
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
            <span className="palette-foot-key">↵</span> run
          </span>
          <span className="palette-foot">
            <span className="palette-foot-key">esc</span> close
          </span>
        </div>
      </div>
    </div>,
    document.body,
  );
}
