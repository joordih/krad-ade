import { useState } from "react";
import type { AttentionKind } from "../../protocol/AttentionKind";
import type { AttentionTarget } from "../../protocol/AttentionTarget";
import {
  inboxHistory,
  inboxWaiting,
  INBOX_FILTERS,
  relativeAge,
  type InboxFilter,
  type InboxRow,
} from "../../state/attention";
import {
  clearAttentionHistoryCommand,
  dismissAttentionCommand,
  seenAttentionCommand,
} from "../../state/commands/attention";
import type { RuntimeView } from "../../state/runtimeView";
import type { AppState, AppStore, RuntimeKey } from "../../state/store";
import { Glyph } from "../primitives/Glyph";
import { Icon, type IconTone } from "../primitives/Icon";
import { Floating } from "../primitives/Menu";
import { sendCommand } from "../primitives/send";

const TITLE = "Attention";
const WAITING_HEADING = "Waiting for you";
const HISTORY_HEADING = "History";
const CLEAR_LABEL = "Clear history";
const JUMP_LABEL = "Jump to the next agent waiting";
const CLOSE_LABEL = "Close attention";
const DISMISS_LABEL = "Dismiss this notice";
const NOTHING_WAITING = "Nothing is waiting for you";
const NO_HISTORY = "Nothing has happened yet";
const UNTITLED_AGENT = "Agent";
const SEPARATOR = " · ";

const KIND_ICON: Record<AttentionKind, string> = {
  permission: "square-lock-02",
  ask: "comment-01",
  error: "cancel-circle",
  finished: "checkmark-circle-02",
};

const KIND_TONE: Record<AttentionKind, IconTone> = {
  permission: "attention",
  ask: "attention",
  error: "error",
  finished: "muted",
};

export function AttentionInbox({
  store,
  state,
  wide,
  onClose,
  onJump,
  onOpen,
}: {
  store: AppStore;
  state: AppState;
  wide: boolean;
  onClose: () => void;
  onJump: () => void;
  onOpen: (runtime: RuntimeKey, target: AttentionTarget) => void;
}) {
  const [filter, setFilter] = useState<InboxFilter>("all");
  const waiting = inboxWaiting(state.views, filter);
  const history = inboxHistory(state.views, filter);
  const hasHistory = Object.values(state.views).some((view) => view.attention.history.length > 0);
  const hasWaiting = Object.values(state.views).some((view) => view.attention.waiting.length > 0);
  const now = Date.now();

  function visit(runtime: RuntimeKey, target: AttentionTarget) {
    sendCommand(store, runtime, seenAttentionCommand(target));
    onOpen(runtime, target);
    if (!wide) onClose();
  }

  function dismiss(runtime: RuntimeKey, target: AttentionTarget) {
    sendCommand(store, runtime, dismissAttentionCommand(target));
  }

  function clearHistory() {
    for (const [runtime, view] of Object.entries(state.views) as [RuntimeKey, RuntimeView][]) {
      if (view.attention.history.length > 0) sendCommand(store, runtime, clearAttentionHistoryCommand());
    }
  }

  function row(entry: InboxRow) {
    const title = entry.title || UNTITLED_AGENT;
    const detail = [entry.target.environment, relativeAge(entry.at, now)].join(SEPARATOR);
    return (
      <div key={`${entry.runtime}:${entry.target.environment}:${entry.target.terminal}:${entry.at}`} className="inbox-row">
        <button className="inbox-main" onClick={() => visit(entry.runtime, entry.target)}>
          <Icon name={KIND_ICON[entry.kind]} size="sm" tone={KIND_TONE[entry.kind]} />
          <span className="inbox-texts">
            <span className="inbox-name">{title}</span>
            <span className="inbox-detail">{detail}</span>
          </span>
        </button>
        {entry.waiting && (
          <button
            className="row-tool inbox-dismiss"
            title={DISMISS_LABEL}
            aria-label={DISMISS_LABEL}
            onClick={() => dismiss(entry.runtime, entry.target)}
          >
            <Icon name="cancel-01" size="sm" />
          </button>
        )}
      </div>
    );
  }

  const content = (
    <>
      <div className="inbox-head">
        <span className="inbox-title">{TITLE}</span>
        <span className="inbox-actions">
          {hasWaiting && (
            <button
              className="round inbox-action"
              title={JUMP_LABEL}
              aria-label={JUMP_LABEL}
              onClick={() => {
                if (!wide) onClose();
                onJump();
              }}
            >
              <Icon name="target-02" size="sm" />
            </button>
          )}
          {hasHistory && (
            <button className="inbox-clear" onClick={clearHistory}>
              {CLEAR_LABEL}
            </button>
          )}
          {wide && (
            <button className="round inbox-action" title={CLOSE_LABEL} aria-label={CLOSE_LABEL} onClick={onClose}>
              <Glyph name="close" />
            </button>
          )}
        </span>
      </div>
      <div className="inbox-filters" role="group" aria-label="Filter attention">
        {INBOX_FILTERS.map((option) => (
          <button
            key={option.value}
            className={option.value === filter ? "inbox-chip selected" : "inbox-chip"}
            aria-pressed={option.value === filter}
            onClick={() => setFilter(option.value)}
          >
            {option.label}
          </button>
        ))}
      </div>
      <div className="inbox-list">
        <div className="inbox-heading">{WAITING_HEADING}</div>
        {waiting.length > 0 ? waiting.map(row) : <p className="inbox-empty">{NOTHING_WAITING}</p>}
        <div className="inbox-heading">{HISTORY_HEADING}</div>
        {history.length > 0 ? history.map(row) : <p className="inbox-empty">{NO_HISTORY}</p>}
      </div>
    </>
  );
  if (wide) {
    return (
      <aside className="attention-panel attention-inbox" aria-label={TITLE}>
        {content}
      </aside>
    );
  }
  return (
    <Floating title={TITLE} wide={wide} onClose={onClose} className="attention-inbox">
      {content}
    </Floating>
  );
}
