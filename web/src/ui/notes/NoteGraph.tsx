import { useRef, useState, type PointerEvent as ReactPointerEvent, type WheelEvent } from "react";
import type { NoteGraphLayout } from "../../state/noteGraph";
import { Icon } from "../primitives/Icon";

const ZOOM_MIN = 0.4;
const ZOOM_MAX = 3;
const ZOOM_STEP = 1.2;
const WHEEL_STEP = 0.0015;
const LABEL_ZOOM = 0.6;
const EMPTY = "The vault has no notes to graph yet.";

type View = { x: number; y: number; k: number };

function clamped(value: number): number {
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, value));
}

export function NoteGraph({
  layout,
  active,
  onOpen,
}: {
  layout: NoteGraphLayout;
  active: string | undefined;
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

  if (layout.nodes.length === 0) {
    return <p className="notes-empty-note">{EMPTY}</p>;
  }

  return (
    <div className="notes-graph">
      <svg
        className="notes-graph-svg"
        viewBox={`0 0 ${layout.width} ${layout.height}`}
        role="img"
        aria-label="Graph of the notes and their links"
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
    </div>
  );
}
