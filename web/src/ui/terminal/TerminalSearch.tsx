import type { Terminal } from "ghostty-web";
import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Icon } from "../primitives/Icon";
import {
  findMatches,
  highlightRanges,
  isRegexValid,
  nextMatchIndex,
  scrollForRow,
  searchStatus,
  type TerminalMatch,
} from "./terminalFind";

const SEARCH_PLACEHOLDER = "Search terminal";
const SEARCH_HINT = "↵ older · ⇧↵ newer · esc close";
const OLDER_LABEL = "Older match";
const NEWER_LABEL = "Newer match";
const CLOSE_LABEL = "Close search";
const CASE_LABEL = "Match case";
const REGEX_LABEL = "Use regular expression";

type SearchText = { lines: string[]; scrollback: number; rows: number };

function readTerminal(term: Terminal): SearchText {
  const buffer = term.buffer.active;
  const lines: string[] = [];
  for (let row = 0; row < buffer.length; row += 1) lines.push(buffer.getLine(row)?.translateToString(true) ?? "");
  return { lines, scrollback: term.getScrollbackLength(), rows: term.rows };
}

function reveal(term: Terminal, match: TerminalMatch, text: SearchText): void {
  term.scrollToLine(scrollForRow(match.row, text.scrollback, text.rows));
}

export function TerminalSearch({ term, onClose }: { term: Terminal | undefined; onClose: () => void }) {
  const input = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [caseSensitive, setCaseSensitive] = useState(false);
  const [regex, setRegex] = useState(false);
  const [index, setIndex] = useState(0);
  const [, setViewport] = useState(0);
  const valid = !regex || isRegexValid(query);

  const found = useMemo(() => {
    if (!term || query === "" || !valid)
      return { text: { lines: [], scrollback: 0, rows: 0 }, matches: [] as TerminalMatch[] };
    const text = readTerminal(term);
    return { text, matches: findMatches(text.lines, query, caseSensitive, regex) };
  }, [term, query, caseSensitive, regex, valid]);

  useEffect(() => input.current?.focus(), []);

  useEffect(() => setIndex(0), [query, caseSensitive, regex]);

  useEffect(() => {
    if (!term) return;
    const off = term.onScroll(() => setViewport((tick) => tick + 1));
    return () => off.dispose();
  }, [term]);

  const total = found.matches.length;
  const current = total === 0 ? 0 : Math.min(index, total - 1);
  const status = searchStatus(current, total, query !== "", !valid);

  function close() {
    term?.clearSelection();
    onClose();
  }

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      term?.clearSelection();
      onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [term, onClose]);

  function go(step: number) {
    if (!term || total === 0) return;
    const next = nextMatchIndex(current, total, step);
    setIndex(next);
    const match = found.matches[next];
    if (match) reveal(term, match, found.text);
  }

  const metrics = term?.renderer?.getMetrics();
  const canvas = term?.element?.querySelector("canvas");
  const highlights =
    term && metrics && canvas
      ? highlightRanges(found.matches, current, term.getScrollbackLength(), term.getViewportY(), term.rows)
      : [];

  return (
    <div className="terminal-search" role="search" aria-label={SEARCH_PLACEHOLDER} title={SEARCH_HINT}>
      <Icon name="search-01" size="sm" tone="muted" />
      <input
        ref={input}
        className="terminal-search-input"
        value={query}
        placeholder={SEARCH_PLACEHOLDER}
        aria-label={SEARCH_PLACEHOLDER}
        autoCapitalize="off"
        autoCorrect="off"
        spellCheck={false}
        onChange={(event) => setQuery(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.preventDefault();
            go(event.shiftKey ? 1 : -1);
          }
        }}
      />
      <button
        className={regex ? "terminal-search-case on" : "terminal-search-case"}
        title={REGEX_LABEL}
        aria-label={REGEX_LABEL}
        aria-pressed={regex}
        onClick={() => setRegex((on) => !on)}
      >
        .*
      </button>
      <button
        className={caseSensitive ? "terminal-search-case on" : "terminal-search-case"}
        title={CASE_LABEL}
        aria-label={CASE_LABEL}
        aria-pressed={caseSensitive}
        onClick={() => setCaseSensitive((on) => !on)}
      >
        Aa
      </button>
      <span
        className={total === 0 && query !== "" ? "terminal-search-status empty" : "terminal-search-status"}
        aria-live="polite"
      >
        {status}
      </span>
      <button className="terminal-search-step" title={OLDER_LABEL} aria-label={OLDER_LABEL} disabled={total === 0} onClick={() => go(-1)}>
        <Icon name="arrow-up-01" size="sm" />
      </button>
      <button className="terminal-search-step" title={NEWER_LABEL} aria-label={NEWER_LABEL} disabled={total === 0} onClick={() => go(1)}>
        <Icon name="arrow-down-01" size="sm" />
      </button>
      <button className="terminal-search-step" title={CLOSE_LABEL} aria-label={CLOSE_LABEL} onClick={close}>
        <Icon name="cancel-01" size="sm" />
      </button>
      {term?.element &&
        createPortal(
          <div className="terminal-highlights" aria-hidden="true">
            {highlights.map((highlight, at) => (
              <span
                key={`${highlight.row}-${highlight.column}-${at}`}
                className={highlight.active ? "terminal-highlight active" : "terminal-highlight"}
                style={{
                  left: (canvas?.offsetLeft ?? 0) + highlight.column * (metrics?.width ?? 0),
                  top: (canvas?.offsetTop ?? 0) + highlight.row * (metrics?.height ?? 0),
                  width: highlight.length * (metrics?.width ?? 0),
                  height: metrics?.height ?? 0,
                }}
              />
            ))}
          </div>,
          term.element,
        )}
    </div>
  );
}
