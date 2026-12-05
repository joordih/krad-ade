import type { Terminal } from "ghostty-web";
import { copyView, type CopyMode } from "./terminalCopyMode";

export function TerminalCopyLayer({ term, mode }: { term: Terminal | undefined; mode: CopyMode | undefined }) {
  const metrics = term?.renderer?.getMetrics();
  const canvas = term?.element?.querySelector("canvas");
  if (!mode || !term || !metrics || !canvas) return null;
  const layer = copyView(mode, term.getScrollbackLength(), term.getViewportY(), term.rows, term.cols);
  return (
    <div className="terminal-copy" aria-hidden="true">
      {layer.ranges.map((range, index) => (
        <span
          key={`${range.row}-${range.start}-${index}`}
          className="terminal-copy-selection"
          style={{
            left: canvas.offsetLeft + range.start * metrics.width,
            top: canvas.offsetTop + range.row * metrics.height,
            width: range.length * metrics.width,
            height: metrics.height,
          }}
        />
      ))}
      {layer.cursor && (
        <span
          className="terminal-copy-cursor"
          style={{
            left: canvas.offsetLeft + layer.cursor.column * metrics.width,
            top: canvas.offsetTop + layer.cursor.row * metrics.height,
            width: metrics.width,
            height: metrics.height,
          }}
        />
      )}
    </div>
  );
}
