import type { FileMatches } from "../../protocol/FileMatches";
import type { FileOpening } from "../../protocol/FileOpening";
import type { FileView } from "../../protocol/FileView";
import type { FoundLine } from "../../protocol/FoundLine";
import { fileNameOf, fileMatchCount, folderOf, linePreview, statusText, type SearchState } from "../../state/search";
import { Icon } from "../primitives/Icon";

const EMPTY_TITLE = "Search in files";
const EMPTY_TEXT = "Type text to search the group's folder.";
const REPLACE_FILE_TITLE = "Replace in this file";
const DISMISS_FILE_TITLE = "Dismiss these results";
const ACCESS_TITLE = "Replacing needs write access";
const SHOW_MATCHES = "Show matches";
const HIDE_MATCHES = "Hide matches";

export function SearchResults({
  state,
  canDrive,
  replaceOpen,
  onOpen,
  onToggleFile,
  onReplaceFile,
  onDismissFile,
}: {
  state: SearchState;
  canDrive: boolean;
  replaceOpen: boolean;
  onOpen: (path: string, view: FileView, opening: FileOpening) => void;
  onToggleFile: (path: string) => void;
  onReplaceFile: (file: FileMatches) => void;
  onDismissFile: (path: string) => void;
}) {
  if (state.pattern.trim() === "") {
    return (
      <div className="empty files-empty search-empty">
        <Icon name="search-01" />
        <strong>{EMPTY_TITLE}</strong>
        <span className="detail">{EMPTY_TEXT}</span>
      </div>
    );
  }
  const status = statusText(state);
  const files = state.matches?.files ?? [];
  return (
    <div className="search-results-wrap">
      {status && <div className={state.failure === undefined ? "search-status" : "search-status error-text"}>{status}</div>}
      <div className="search-results" id="side-search-results">
        {files.map((file) => (
          <SearchFile
            key={file.path}
            file={file}
            collapsed={state.collapsed.has(file.path)}
            replacement={replaceOpen ? state.replacement : undefined}
            canDrive={canDrive}
            replaceOpen={replaceOpen}
            replacing={state.replacing}
            onOpen={onOpen}
            onToggle={onToggleFile}
            onReplace={onReplaceFile}
            onDismiss={onDismissFile}
          />
        ))}
      </div>
    </div>
  );
}

function SearchFile({
  file,
  collapsed,
  replacement,
  canDrive,
  replaceOpen,
  replacing,
  onOpen,
  onToggle,
  onReplace,
  onDismiss,
}: {
  file: FileMatches;
  collapsed: boolean;
  replacement: string | undefined;
  canDrive: boolean;
  replaceOpen: boolean;
  replacing: boolean;
  onOpen: (path: string, view: FileView, opening: FileOpening) => void;
  onToggle: (path: string) => void;
  onReplace: (file: FileMatches) => void;
  onDismiss: (path: string) => void;
}) {
  const count = fileMatchCount(file);
  return (
    <section className="search-file">
      <div className="search-file-head">
        <button
          className="search-file-toggle"
          aria-expanded={!collapsed}
          aria-label={collapsed ? SHOW_MATCHES : HIDE_MATCHES}
          onClick={() => onToggle(file.path)}
        >
          <span className={collapsed ? "search-chevron" : "search-chevron open"}>
            <Icon name="arrow-down-01" size="xs" />
          </span>
          <Icon name="file-01" size="xs" tone="muted" />
          <span className="search-file-name">{fileNameOf(file.path)}</span>
          <span className="search-file-folder">{folderOf(file.path)}</span>
          <span className="search-file-count">{count}</span>
        </button>
        <div className="search-file-actions">
          {replaceOpen && !replacing && (
            <button
              className="round search-file-action"
              title={canDrive ? REPLACE_FILE_TITLE : ACCESS_TITLE}
              aria-label={REPLACE_FILE_TITLE}
              disabled={!canDrive}
              onClick={() => onReplace(file)}
            >
              <Icon name="repeat" size="xs" />
            </button>
          )}
          <button
            className="round search-file-action"
            title={DISMISS_FILE_TITLE}
            aria-label={DISMISS_FILE_TITLE}
            onClick={() => onDismiss(file.path)}
          >
            <Icon name="cancel-01" size="xs" />
          </button>
        </div>
      </div>
      {!collapsed && file.lines.map((line) => <SearchLine key={`${file.path}/${line.line}`} line={line} replacement={replacement} onOpen={onOpen} path={file.path} />)}
    </section>
  );
}

function SearchLine({
  line,
  replacement,
  path,
  onOpen,
}: {
  line: FoundLine;
  replacement: string | undefined;
  path: string;
  onOpen: (path: string, view: FileView, opening: FileOpening) => void;
}) {
  const parts = linePreview(line, replacement);
  return (
    <button className="search-line" onClick={() => onOpen(path, "edit", "pinned")}>
      <span className="search-line-number">{line.line}</span>
      <span className="search-line-text">
        {parts.map((part, at) =>
          part.mark ? (
            <span key={at} className={`search-mark ${part.mark}`}>
              {part.text}
            </span>
          ) : (
            <span key={at}>{part.text}</span>
          ),
        )}
      </span>
    </button>
  );
}
