import { useRef, type KeyboardEvent, type PointerEvent } from "react";
import { MAX_SIDEBAR_WIDTH, MIN_SIDEBAR_WIDTH } from "../../state/shellPrefs";

const RESIZE_LABEL = "Resize the sidebar";
const KEY_STEP = 16;
const STEPS: Record<string, number> = { ArrowLeft: -KEY_STEP, ArrowRight: KEY_STEP };

export function SidebarDivider({
  width,
  onResize,
  onSettled,
}: {
  width: number;
  onResize: (width: number) => void;
  onSettled: (width: number) => void;
}) {
  const start = useRef<{ pointer: number; width: number } | undefined>(undefined);

  function move(event: PointerEvent<HTMLDivElement>) {
    if (start.current) onResize(start.current.width + event.clientX - start.current.pointer);
  }

  function release() {
    if (!start.current) return;
    start.current = undefined;
    onSettled(width);
  }

  function key(event: KeyboardEvent<HTMLDivElement>) {
    const step = STEPS[event.key];
    if (step === undefined) return;
    event.preventDefault();
    onSettled(width + step);
  }

  return (
    <div
      className="sidebar-divider"
      role="separator"
      aria-orientation="vertical"
      aria-label={RESIZE_LABEL}
      aria-valuenow={width}
      aria-valuemin={MIN_SIDEBAR_WIDTH}
      aria-valuemax={MAX_SIDEBAR_WIDTH}
      tabIndex={0}
      onPointerDown={(event) => {
        event.preventDefault();
        event.currentTarget.setPointerCapture(event.pointerId);
        start.current = { pointer: event.clientX, width };
      }}
      onPointerMove={move}
      onPointerUp={release}
      onPointerCancel={release}
      onKeyDown={key}
    />
  );
}
