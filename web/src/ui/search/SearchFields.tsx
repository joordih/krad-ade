import type { SearchState } from "../../state/search";
import { Icon } from "../primitives/Icon";

const FIND_PLACEHOLDER = "Search in files";
const REPLACE_PLACEHOLDER = "Replace";
const INCLUDE_PLACEHOLDER = "Files to include, as *.rs, src/**";
const EXCLUDE_PLACEHOLDER = "Files to exclude, as target, *.lock";
const CASE_LABEL = "Aa";
const WORD_LABEL = "ab";
const REGEX_LABEL = ".*";
const CASE_TITLE = "Match case";
const WORD_TITLE = "Match whole word";
const REGEX_TITLE = "Use regular expression";
const REPLACE_DRAWER_TITLE = "Toggle replace";
const FILTERS_DRAWER_TITLE = "Toggle files to include and exclude";
const CLEAR_TITLE = "Clear the search";
const REPLACE_ALL_TITLE = "Replace in all files";
const UNDO_TITLE = "Restore the files as they were before the last replacement";
const UNDO_LABEL = "Undo replace";
const ACCESS_TITLE = "Replacing needs write access";

export function SearchFindRow({
  state,
  autoFocus,
  replaceOpen,
  filtersOpen,
  onChange,
  onToggleReplace,
  onToggleFilters,
}: {
  state: SearchState;
  autoFocus: boolean;
  replaceOpen: boolean;
  filtersOpen: boolean;
  onChange: (patch: Partial<SearchState>) => void;
  onToggleReplace: () => void;
  onToggleFilters: () => void;
}) {
  return (
    <div className="search-field-row search-find-row">
      <div className="search-input-wrap">
        <input
          className="search-input"
          type="text"
          value={state.pattern}
          placeholder={FIND_PLACEHOLDER}
          aria-label={FIND_PLACEHOLDER}
          autoFocus={autoFocus}
          onChange={(event) => onChange({ pattern: event.currentTarget.value })}
        />
        {state.pattern !== "" && (
          <button
            className="search-clear"
            title={CLEAR_TITLE}
            aria-label={CLEAR_TITLE}
            onClick={() => onChange({ pattern: "" })}
          >
            <Icon name="cancel-01" size="xs" />
          </button>
        )}
      </div>
      <button
        className={state.caseSensitive ? "search-option on" : "search-option"}
        title={CASE_TITLE}
        aria-label={CASE_TITLE}
        aria-pressed={state.caseSensitive}
        onClick={() => onChange({ caseSensitive: !state.caseSensitive })}
      >
        {CASE_LABEL}
      </button>
      <button
        className={state.wholeWord ? "search-option on" : "search-option"}
        title={WORD_TITLE}
        aria-label={WORD_TITLE}
        aria-pressed={state.wholeWord}
        onClick={() => onChange({ wholeWord: !state.wholeWord })}
      >
        {WORD_LABEL}
      </button>
      <button
        className={state.regex ? "search-option on" : "search-option"}
        title={REGEX_TITLE}
        aria-label={REGEX_TITLE}
        aria-pressed={state.regex}
        onClick={() => onChange({ regex: !state.regex })}
      >
        {REGEX_LABEL}
      </button>
      <button
        className={replaceOpen ? "round search-tool on" : "round search-tool"}
        title={REPLACE_DRAWER_TITLE}
        aria-label={REPLACE_DRAWER_TITLE}
        aria-pressed={replaceOpen}
        onClick={onToggleReplace}
      >
        <Icon name="exchange-01" size="xs" />
      </button>
      <button
        className={filtersOpen ? "round search-tool on" : "round search-tool"}
        title={FILTERS_DRAWER_TITLE}
        aria-label={FILTERS_DRAWER_TITLE}
        aria-pressed={filtersOpen}
        onClick={onToggleFilters}
      >
        <Icon name="more-horizontal" size="xs" />
      </button>
    </div>
  );
}

export function SearchReplaceRow({
  state,
  canDrive,
  canReplaceAll,
  onChange,
  onReplaceAll,
  onUndo,
}: {
  state: SearchState;
  canDrive: boolean;
  canReplaceAll: boolean;
  onChange: (patch: Partial<SearchState>) => void;
  onReplaceAll: () => void;
  onUndo: () => void;
}) {
  return (
    <div className="search-replace">
      <div className="search-field-row">
        <input
          className="search-input"
          type="text"
          value={state.replacement}
          placeholder={REPLACE_PLACEHOLDER}
          aria-label={REPLACE_PLACEHOLDER}
          onChange={(event) => onChange({ replacement: event.currentTarget.value })}
        />
        <button
          className="round search-tool"
          title={canDrive ? REPLACE_ALL_TITLE : ACCESS_TITLE}
          aria-label={REPLACE_ALL_TITLE}
          disabled={!canDrive || !canReplaceAll || state.replacing}
          onClick={onReplaceAll}
        >
          <Icon name="repeat" size="xs" />
        </button>
      </div>
      {state.undos && !state.replacing && (
        <div className="search-undo">
          <button className="button search-undo-button" title={UNDO_TITLE} onClick={onUndo}>
            {UNDO_LABEL}
          </button>
        </div>
      )}
    </div>
  );
}

export function SearchFilters({
  include,
  exclude,
  onChange,
}: {
  include: string;
  exclude: string;
  onChange: (patch: Partial<SearchState>) => void;
}) {
  return (
    <div className="search-filters">
      <input
        className="search-input"
        type="text"
        value={include}
        placeholder={INCLUDE_PLACEHOLDER}
        aria-label={INCLUDE_PLACEHOLDER}
        onChange={(event) => onChange({ include: event.currentTarget.value })}
      />
      <input
        className="search-input"
        type="text"
        value={exclude}
        placeholder={EXCLUDE_PLACEHOLDER}
        aria-label={EXCLUDE_PLACEHOLDER}
        onChange={(event) => onChange({ exclude: event.currentTarget.value })}
      />
    </div>
  );
}
