import { Icon } from "../primitives/Icon";

const SEARCH_LABEL = "Search terminal";
const COPY_LABEL = "Copy selection";
const PASTE_LABEL = "Paste";
const CLEAR_LABEL = "Clear terminal";
const BOTTOM_LABEL = "Scroll to bottom";
const ZOOM_OUT_LABEL = "Zoom out";
const ZOOM_IN_LABEL = "Zoom in";
const RESET_LABEL = "Reset font size";
const INTERRUPT_LABEL = "Send interrupt";

export function TerminalToolbar({
  searchOpen,
  fontPercent,
  onSearch,
  onCopy,
  onPaste,
  onClear,
  onBottom,
  onZoomOut,
  onZoomIn,
  onResetFont,
  onInterrupt,
}: {
  searchOpen: boolean;
  fontPercent: number;
  onSearch: () => void;
  onCopy: () => void;
  onPaste: () => void;
  onClear: () => void;
  onBottom: () => void;
  onZoomOut: () => void;
  onZoomIn: () => void;
  onResetFont: () => void;
  onInterrupt: () => void;
}) {
  return (
    <div className="terminal-toolbar" role="toolbar" aria-label="Terminal actions">
      <button
        className={searchOpen ? "terminal-tool on" : "terminal-tool"}
        title={SEARCH_LABEL}
        aria-label={SEARCH_LABEL}
        aria-pressed={searchOpen}
        onClick={onSearch}
      >
        <Icon name="search-01" size="sm" />
      </button>
      <button className="terminal-tool" title={COPY_LABEL} aria-label={COPY_LABEL} onClick={onCopy}>
        <Icon name="copy-01" size="sm" />
      </button>
      <button className="terminal-tool" title={PASTE_LABEL} aria-label={PASTE_LABEL} onClick={onPaste}>
        <Icon name="attachment-01" size="sm" />
      </button>
      <button className="terminal-tool" title={CLEAR_LABEL} aria-label={CLEAR_LABEL} onClick={onClear}>
        <Icon name="minus-sign" size="sm" />
      </button>
      <button className="terminal-tool" title={BOTTOM_LABEL} aria-label={BOTTOM_LABEL} onClick={onBottom}>
        <Icon name="arrow-down-01" size="sm" />
      </button>
      <span className="terminal-tool-group">
        <button className="terminal-tool text" title={ZOOM_OUT_LABEL} aria-label={ZOOM_OUT_LABEL} onClick={onZoomOut}>
          A−
        </button>
        <button className="terminal-tool text" title={RESET_LABEL} aria-label={RESET_LABEL} onClick={onResetFont}>
          {fontPercent}%
        </button>
        <button className="terminal-tool text" title={ZOOM_IN_LABEL} aria-label={ZOOM_IN_LABEL} onClick={onZoomIn}>
          A+
        </button>
      </span>
      <button className="terminal-tool text" title={INTERRUPT_LABEL} aria-label={INTERRUPT_LABEL} onClick={onInterrupt}>
        ^C
      </button>
    </div>
  );
}
