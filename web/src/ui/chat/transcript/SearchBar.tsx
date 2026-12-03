import { useEffect, useRef, type KeyboardEvent } from "react";
import { Icon } from "../../primitives/Icon";
import type { HistoryHit } from "./historySearch";

const PLACEHOLDER = "Search this chat";
const PREV = "Previous match";
const NEXT = "Next match";
const CLOSE = "Close search";
const HISTORY = "Search all chats";
const NO_MATCHES = "No matches";
const SEARCHING = "Searching…";
const HISTORY_EMPTY = "No matches in other chats";

export function SearchBar({
  query,
  total,
  active,
  busy,
  history,
  searched,
  onQuery,
  onStep,
  onHistory,
  onJump,
  onClose,
}: {
  query: string;
  total: number;
  active: number;
  busy: boolean;
  history: HistoryHit[];
  searched: boolean;
  onQuery: (query: string) => void;
  onStep: (forward: boolean) => void;
  onHistory: () => void;
  onJump: (terminal: number) => void;
  onClose: () => void;
}) {
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    field.current?.focus();
  }, []);

  function keyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      onClose();
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      onStep(!event.shiftKey);
    }
  }

  const count = query.trim() ? (total > 0 ? `${active + 1} / ${total}` : NO_MATCHES) : "";

  return (
    <div className="chat-search">
      <div className="chat-search-field">
        <Icon name="search-01" size="sm" tone="muted" />
        <input
          ref={field}
          className="chat-search-input"
          value={query}
          placeholder={PLACEHOLDER}
          aria-label={PLACEHOLDER}
          onChange={(event) => onQuery(event.target.value)}
          onKeyDown={keyDown}
        />
        {count && <span className="chat-search-count">{count}</span>}
        <button className="chat-search-button" title={PREV} aria-label={PREV} disabled={total === 0} onClick={() => onStep(false)}>
          <Icon name="arrow-up-01" size="sm" />
        </button>
        <button className="chat-search-button" title={NEXT} aria-label={NEXT} disabled={total === 0} onClick={() => onStep(true)}>
          <Icon name="arrow-down-01" size="sm" />
        </button>
        <button className="chat-search-button close" title={CLOSE} aria-label={CLOSE} onClick={onClose}>
          <Icon name="cancel-01" size="sm" />
        </button>
      </div>
      <button className="chat-search-history" onClick={onHistory} disabled={!query.trim() || busy}>
        <Icon name="search-01" size="xs" tone="muted" />
        {busy ? SEARCHING : HISTORY}
      </button>
      {searched && !busy && (
        <div className="chat-search-hits">
          {history.length === 0 ? (
            <div className="chat-search-empty">{HISTORY_EMPTY}</div>
          ) : (
            history.map((hit, index) => (
              <button key={`${hit.candidate.terminal}-${index}`} className="chat-search-hit" onClick={() => onJump(hit.candidate.terminal)}>
                <span className="chat-search-hit-title">{hit.candidate.title}</span>
                <span className="chat-search-hit-snippet">{hit.snippet}</span>
              </button>
            ))
          )}
        </div>
      )}
    </div>
  );
}
