import { useRef, type CSSProperties, type PointerEvent } from "react";
import type { ThemedToken } from "shiki/core";
import type { CodeDiagnostic } from "../../protocol/CodeDiagnostic";
import type { DiagnosticSeverity } from "../../protocol/DiagnosticSeverity";
import { inlineProblems, lineRuns } from "./diagnosticSpans";
import { minimapFraction, minimapRows, minimapScrollTop, minimapWidth } from "./minimap";
import { gutterDigits } from "./treeRows";

const FONT_STYLE_ITALIC = 1;
const FONT_STYLE_BOLD = 2;
const BOLD_WEIGHT = 700;
const LINE_ID_PREFIX = "file-line-";

export function lineId(line: number): string {
  return `${LINE_ID_PREFIX}${line + 1}`;
}

function tokenStyle(token: ThemedToken): CSSProperties {
  const style: CSSProperties = {};
  if (token.color) style.color = token.color;
  const font = token.fontStyle ?? 0;
  if (font & FONT_STYLE_ITALIC) style.fontStyle = "italic";
  if (font & FONT_STYLE_BOLD) style.fontWeight = BOLD_WEIGHT;
  return style;
}

export function CodeLines({
  lines,
  tokens,
  markers,
  diagnostics,
  focusLine,
}: {
  lines: readonly string[];
  tokens: ThemedToken[][] | undefined;
  markers: ReadonlyMap<number, DiagnosticSeverity>;
  diagnostics: readonly CodeDiagnostic[];
  focusLine?: number;
}) {
  const styled = tokens && tokens.length === lines.length ? tokens : undefined;
  const gutter = { "--krad-web-gutter": gutterDigits(Math.max(lines.length, 1)) } as CSSProperties;
  const problems = inlineProblems(diagnostics, lines);
  const minimap = minimapRows(lines, diagnostics);
  const scroll = useRef<HTMLDivElement>(null);
  const dragging = useRef(false);

  function scrollAt(clientY: number, rail: HTMLElement) {
    const node = scroll.current;
    if (!node) return;
    const rect = rail.getBoundingClientRect();
    node.scrollTop = minimapScrollTop(
      minimapFraction(clientY, rect.top, rect.height),
      node.scrollHeight,
      node.clientHeight,
    );
  }

  function grab(event: PointerEvent<HTMLDivElement>) {
    dragging.current = true;
    event.currentTarget.setPointerCapture(event.pointerId);
    scrollAt(event.clientY, event.currentTarget);
  }

  function follow(event: PointerEvent<HTMLDivElement>) {
    if (dragging.current) scrollAt(event.clientY, event.currentTarget);
  }

  function release() {
    dragging.current = false;
  }

  return (
    <div className="code-frame">
      <div className="code-scroll" ref={scroll}>
        <div className="code-lines" style={gutter}>
          {lines.map((line, index) => {
            const severity = markers.get(index);
            const row = styled?.[index];
            const classes = ["code-line"];
            if (severity) classes.push(`has-${severity}`);
            if (index === focusLine) classes.push("is-target");
            const runs = lineRuns(line, row, problems.get(index) ?? []);
            return (
              <div key={index} id={lineId(index)} className={classes.join(" ")}>
                <span className="code-line-number">{index + 1}</span>
                <span className="code-text">
                  {runs.map((run, at) => (
                    <span
                      key={at}
                      style={run.token ? tokenStyle(run.token) : undefined}
                      className={run.severity ? `code-inline-${run.severity}` : undefined}
                    >
                      {run.text}
                    </span>
                  ))}
                </span>
              </div>
            );
          })}
        </div>
      </div>
      <div
        className="code-minimap"
        aria-hidden="true"
        onPointerDown={grab}
        onPointerMove={follow}
        onPointerUp={release}
        onPointerCancel={release}
      >
        {minimap.map((row, index) => (
          <span
            key={index}
            className={row.severity ? `code-minimap-row has-${row.severity}` : "code-minimap-row"}
            style={{ width: minimapWidth(row) }}
          />
        ))}
      </div>
    </div>
  );
}
