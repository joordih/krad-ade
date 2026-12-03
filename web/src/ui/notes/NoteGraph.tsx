import { useRef, useState, type PointerEvent as ReactPointerEvent, type WheelEvent } from "react";
import type { NoteGraphLayout } from "../../state/noteGraph";
import { Icon } from "../primitives/Icon";

export type NoteGraphMode = "vault" | "local";

const ZOOM_MIN = 0.4;
const ZOOM_MAX = 3;
const ZOOM_STEP = 1.2;
const WHEEL_STEP = 0.0015;
const LABEL_ZOOM = 0.6;
const EMPTY = "The vault has no notes to graph yet.";
const NO_ACTIVE = "Open a note to see the graph around it.";
const WHOLE = "Whole vault";
const LOCAL = "Local graph";
const DEPTH = "Depth";
const DEPTHS = [1, 2, 3, 4, 5];

type View = { x: number; y: number; k: number };

function clamped(value: number): number {
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, value));
}

export function NoteGraph({
  layout,
  active,
  mode,
  depth,
  onMode,
  onDepth,
  onOpen,
}: {
  layout: NoteGraphLayout;
  active: string | undefined;
  mode: NoteGraphMode;
  depth: number;
  onMode: (mode: NoteGraphMode) => void;
  onDepth: (depth: number) => void;
  onOpen: (path: string) => void;
}) {
  const [view, setView] = useState<View>({ x: 0, y: 0, k: 1 });
  const drag = useRef<{ x: number; y: number; viewX: number; viewY: number } | undefined>(undefined);

  function zoomTo(next: number) {
    setView((current) => {
      const k = clamped(next);
      const ratio = k / current.k;
      const centerX = layout.width / 2;
      const centerY = layout.height / 2;
      return {
        k,
        x: centerX - (centerX - current.x) * ratio,
        y: centerY - (centerY - current.y) * ratio,
      };
    });
  }

  function start(event: ReactPointerEvent<SVGSVGElement>) {
    if ((event.target as Element).closest(".notes-graph-node")) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { x: event.clientX, y: event.clientY, viewX: view.x, viewY: view.y };
  }

  function move(event: ReactPointerEvent<SVGSVGElement>) {
    const start = drag.current;
    if (!start) return;
    setView((current) => ({ ...current, x: start.viewX + event.clientX - start.x, y: start.viewY + event.clientY - start.y }));
  }

  function stop(event: ReactPointerEvent<SVGSVGElement>) {
    drag.current = undefined;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
  }

  function wheel(event: WheelEvent<SVGSVGElement>) {
    zoomTo(view.k - event.deltaY * WHEEL_STEP);
  }

  const empty = layout.nodes.length === 0;
  return (
    <div className="notes-graph">
      <header className="notes-graph-head">
        <div className="notes-graph-modes" role="group" aria-label="Graph scope">
          <button
            className={`notes-graph-mode${mode === "vault" ? " picked" : ""}`}
            type="button"
            aria-pressed={mode === "vault"}
            onClick={() => onMode("vault")}
          >
            {WHOLE}
          </button>
          <button
            className={`notes-graph-mode${mode === "local" ? " picked" : ""}`}
            type="button"
            aria-pressed={mode === "local"}
            onClick={() => onMode("local")}
          >
            {LOCAL}
          </button>
        </div>
        {mode === "local" && (
          <label className="notes-graph-depth">
            <span>{DEPTH}</span>
            <select value={depth} onChange={(event) => onDepth(Number(event.target.value))}>
              {DEPTHS.map((value) => (
                <option value={value} key={value}>
                  {value}
                </option>
              ))}
            </select>
          </label>
        )}
      </header>
      {empty ? (
        <p className="notes-empty-note">{mode === "local" && !active ? NO_ACTIVE : EMPTY}</p>
      ) : (
        <svg
          className="notes-graph-svg"
          viewBox={`0 0 ${layout.width} ${layout.height}`}
          role="img"
          aria-label={mode === "local" ? "Local graph of the active note" : "Graph of the notes and their links"}
          onPointerDown={start}
          onPointerMove={move}
          onPointerUp={stop}
          onPointerCancel={stop}
          onWheel={wheel}
        >
          <g transform={`translate(${view.x} ${view.y}) scale(${view.k})`}>
            {layout.edges.map((edge) => {
              const from = layout.nodes[edge.from];
              const to = layout.nodes[edge.to];
              if (!from || !to) return null;
              return (
                <line
                  key={`${edge.from}-${edge.to}`}
                  className="notes-graph-edge"
                  x1={from.x}
                  y1={from.y}
                  x2={to.x}
                  y2={to.y}
                />
              );
            })}
            {layout.nodes.map((node) => (
              <g
                key={node.path}
                className={`notes-graph-node${node.path === active ? " active" : ""}`}
                tabIndex={0}
                role="button"
                aria-label={node.path}
                onClick={() => onOpen(node.path)}
                onKeyDown={(event) => {
                  if (event.key === "Enter" || event.key === " ") onOpen(node.path);
                }}
              >
                <title>{node.path}</title>
                <circle cx={node.x} cy={node.y} r={node.radius} />
                {view.k >= LABEL_ZOOM && (
                  <text x={node.x} y={node.y + node.radius + 12} textAnchor="middle">
                    {node.label}
                  </text>
                )}
              </g>
            ))}
          </g>
        </svg>
      )}
      {!empty && (
        <div className="notes-graph-tools">
          <button className="round notes-tool" type="button" title="Zoom in" aria-label="Zoom in" onClick={() => zoomTo(view.k * ZOOM_STEP)}>
            <Icon name="add-01" size="sm" />
          </button>
          <button className="round notes-tool" type="button" title="Zoom out" aria-label="Zoom out" onClick={() => zoomTo(view.k / ZOOM_STEP)}>
            <Icon name="minus-sign" size="sm" />
          </button>
          <button className="round notes-tool" type="button" title="Reset the view" aria-label="Reset the view" onClick={() => setView({ x: 0, y: 0, k: 1 })}>
            <Icon name="refresh" size="sm" />
          </button>
        </div>
      )}
    </div>
  );
}
