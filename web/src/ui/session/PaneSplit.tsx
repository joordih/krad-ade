import { useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { clampShare, paneById, snapShare, type Arrangement, type Pane, type PaneAxis, type PaneNode } from "../../state/panes";

export function PaneTree({
  node,
  arrangement,
  renderPane,
  onFocus,
  onResize,
}: {
  node: PaneNode;
  arrangement: Arrangement;
  renderPane: (pane: Pane) => ReactNode;
  onFocus: (paneId: string) => void;
  onResize: (splitId: string, ratio: number) => void;
}) {
  if (node.kind === "pane") {
    const pane = paneById(arrangement, node.id);
    if (!pane) return null;
    const classes = ["pane-card"];
    if (arrangement.panes.length > 1 && arrangement.focused === pane.id) classes.push("focused");
    return (
      <div className={classes.join(" ")} data-pane={pane.id} onPointerDown={() => onFocus(pane.id)}>
        {renderPane(pane)}
      </div>
    );
  }
  const style: CSSProperties =
    node.axis === "horizontal"
      ? { gridTemplateColumns: `${node.ratio}fr var(--krad-web-pane-divider) ${1 - node.ratio}fr` }
      : { gridTemplateRows: `${node.ratio}fr var(--krad-web-pane-divider) ${1 - node.ratio}fr` };
  return (
    <div className={`pane-split ${node.axis}`} style={style} data-split={node.id}>
      <div className="pane-slot">
        <PaneTree node={node.first} arrangement={arrangement} renderPane={renderPane} onFocus={onFocus} onResize={onResize} />
      </div>
      <PaneDivider axis={node.axis} split={node.id} ratio={node.ratio} onResize={onResize} />
      <div className="pane-slot">
        <PaneTree node={node.second} arrangement={arrangement} renderPane={renderPane} onFocus={onFocus} onResize={onResize} />
      </div>
    </div>
  );
}

function PaneDivider({
  axis,
  split,
  ratio,
  onResize,
}: {
  axis: PaneAxis;
  split: string;
  ratio: number;
  onResize: (splitId: string, ratio: number) => void;
}) {
  const [dragging, setDragging] = useState(false);
  const last = useRef<number | undefined>(undefined);

  function preview(host: HTMLElement, value: number) {
    const share = Math.min(1, Math.max(0, value));
    const track = `${share}fr var(--krad-web-pane-divider) ${1 - share}fr`;
    if (axis === "horizontal") host.style.gridTemplateColumns = track;
    else host.style.gridTemplateRows = track;
  }

  function move(event: PointerEvent<HTMLDivElement>) {
    const host = event.currentTarget.parentElement;
    if (!host || !event.currentTarget.hasPointerCapture(event.pointerId)) return;
    const rect = host.getBoundingClientRect();
    const x = (event.clientX - rect.left) / rect.width;
    const y = (event.clientY - rect.top) / rect.height;
    const value = axis === "horizontal" ? x : y;
    last.current = value;
    preview(host, value);
  }

  function release(event: PointerEvent<HTMLDivElement>) {
    const host = event.currentTarget.parentElement;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
    setDragging(false);
    const value = last.current;
    last.current = undefined;
    if (value === undefined) return;
    const target = snapShare(clampShare(value));
    if (host) preview(host, target);
    onResize(split, target);
  }

  function cancel(event: PointerEvent<HTMLDivElement>) {
    last.current = undefined;
    setDragging(false);
    const host = event.currentTarget.parentElement;
    if (host) preview(host, ratio);
  }

  function key(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight" && event.key !== "ArrowUp" && event.key !== "ArrowDown") {
      return;
    }
    event.preventDefault();
    const forward = event.key === "ArrowRight" || event.key === "ArrowDown";
    const backward = event.key === "ArrowLeft" || event.key === "ArrowUp";
    if (forward) onResize(split, ratio + 0.02);
    else if (backward) onResize(split, ratio - 0.02);
  }

  return (
    <div
      className={dragging ? `pane-divider ${axis} dragging` : `pane-divider ${axis}`}
      role="separator"
      aria-orientation={axis === "horizontal" ? "vertical" : "horizontal"}
      aria-valuenow={Math.round(ratio * 100)}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-label="Resize panes"
      tabIndex={0}
      title="Drag to resize"
      onPointerDown={(event) => {
        event.preventDefault();
        event.currentTarget.setPointerCapture(event.pointerId);
        setDragging(true);
      }}
      onPointerMove={move}
      onPointerUp={release}
      onPointerCancel={cancel}
      onDoubleClick={() => onResize(split, 0.5)}
      onKeyDown={key}
    />
  );
}
