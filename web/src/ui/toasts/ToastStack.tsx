import {
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type CSSProperties,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { createPortal } from "react-dom";
import type { ToastLifetime } from "../../protocol/ToastLifetime";
import type { ToastPlacement } from "../../protocol/ToastPlacement";
import { isMacPlatform } from "../../state/keymap";
import { lifetimeOf, toasts, type Toast, type ToastLevel } from "../../state/toasts";
import {
  clearStoredPlacement,
  placementOf,
  readStoredPlacement,
  snapPoint,
  toastOffsets,
  toastStackLayout,
  writeStoredPlacement,
  type ToastFrame,
} from "../../state/toastPlacement";
import { Icon } from "../primitives/Icon";
import { ToastMenu, type ToastMenuPoint } from "./ToastMenu";

const TICK_MS = 250;
const DISMISS_LABEL = "Dismiss notification";
const MENU_LABEL = "Notification actions";
const MOVE_LABEL = "Move notifications";
const DONE_LABEL = "Done";
const RESET_LABEL = "Reset";
const WINDOW_INSET_FALLBACK = 8;
const TOOLBAR_FALLBACK = 40;
const SPACE_2_FALLBACK = 8;
const SPACE_3_FALLBACK = 12;
const SIDEBAR_FALLBACK = 0;

const ICONS: Record<ToastLevel, string> = {
  info: "information-circle",
  success: "checkmark-circle-02",
  warning: "alert-02",
  error: "alert-circle",
};

type DragStart = { pointerId: number; dx: number; dy: number };

function tokenPx(name: string, fallback: number): number {
  const raw = getComputedStyle(document.documentElement).getPropertyValue(name);
  const value = Number.parseFloat(raw);
  return Number.isFinite(value) ? value : fallback;
}

function currentFrame(): ToastFrame {
  const inset = tokenPx("--krad-window-inset", WINDOW_INSET_FALLBACK);
  const toolbar = tokenPx("--krad-toolbar-h", TOOLBAR_FALLBACK);
  const space2 = tokenPx("--krad-space-2", SPACE_2_FALLBACK);
  const space3 = tokenPx("--krad-space-3", SPACE_3_FALLBACK);
  return {
    width: window.innerWidth,
    height: window.innerHeight,
    edge: inset + space3,
    top: inset + toolbar + inset + space2,
    sidebar: SIDEBAR_FALLBACK,
  };
}

function useFrame(): ToastFrame {
  const [frame, setFrame] = useState(currentFrame);
  useEffect(() => {
    const update = () => setFrame(currentFrame());
    addEventListener("resize", update);
    return () => removeEventListener("resize", update);
  }, []);
  return frame;
}

function placementHint(mac: boolean): string {
  return `Drag to place toasts. Hold ${mac ? "⌥" : "Alt"} to drop freely.`;
}

function inset(value: number, edge: "top" | "right" | "bottom" | "left"): string {
  return `calc(${value}px + env(safe-area-inset-${edge}))`;
}

function ToastCard({ toast, onMenu }: { toast: Toast; onMenu: (toast: Toast, point: ToastMenuPoint) => void }) {
  const alert = toast.level === "warning" || toast.level === "error";
  function menuAt(event: ReactMouseEvent<HTMLElement>) {
    event.preventDefault();
    const rect = event.currentTarget.getBoundingClientRect();
    onMenu(toast, { x: rect.left, y: rect.bottom });
  }
  return (
    <div
      className={`toast toast-${toast.level}`}
      role={alert ? "alert" : "status"}
      onContextMenu={(event) => {
        event.preventDefault();
        onMenu(toast, { x: event.clientX, y: event.clientY });
      }}
      onPointerEnter={() => toasts.hold(toast.id, true)}
      onPointerLeave={() => toasts.hold(toast.id, false)}
      onFocusCapture={() => toasts.hold(toast.id, true)}
      onBlurCapture={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) toasts.hold(toast.id, false);
      }}
    >
      <span className="toast-icon">
        <Icon name={ICONS[toast.level]} size="sm" />
      </span>
      <span className="toast-text">{toast.text}</span>
      {toast.action && (
        <button
          className="toast-action"
          onClick={() => {
            toasts.dismiss(toast.id);
            toast.action?.run();
          }}
        >
          {toast.action.label}
        </button>
      )}
      <button className="toast-close" title={MENU_LABEL} aria-label={MENU_LABEL} onClick={menuAt}>
        <Icon name="more-horizontal" size="sm" />
      </button>
      <button className="toast-close" title={DISMISS_LABEL} aria-label={DISMISS_LABEL} onClick={() => toasts.dismiss(toast.id)}>
        <Icon name="cancel-01" size="sm" />
      </button>
    </div>
  );
}

export function ToastStack({ lifetime, placement }: { lifetime?: ToastLifetime; placement?: ToastPlacement | null }) {
  const state = useSyncExternalStore(toasts.subscribe, toasts.snapshot);
  const frame = useFrame();
  const [stored, setStored] = useState<ToastPlacement | null>(() => readStoredPlacement());
  const [placing, setPlacing] = useState(false);
  const [draft, setDraft] = useState<ToastPlacement>();
  const [menu, setMenu] = useState<{ toast: Toast; point: ToastMenuPoint }>();
  const dragStart = useRef<DragStart | undefined>(undefined);
  const mac = isMacPlatform(navigator.platform);
  const chosen = draft ?? stored ?? placement ?? null;
  const layout = toastStackLayout(chosen, frame);
  const offset = toastOffsets(layout, frame);
  const positioned = chosen !== null || placing;

  const placementX = placement?.x;
  const placementY = placement?.y;

  useEffect(() => {
    if (placementX === undefined || placementY === undefined) return;
    clearStoredPlacement();
    setStored(null);
  }, [placementX, placementY]);

  useEffect(() => {
    const timer = window.setInterval(() => toasts.expire(Date.now(), lifetimeOf(lifetime)), TICK_MS);
    return () => window.clearInterval(timer);
  }, [lifetime]);

  useEffect(() => {
    if (menu && !state.shown.some((toast) => toast.id === menu.toast.id)) setMenu(undefined);
  }, [menu, state.shown]);

  function startDrag(event: ReactPointerEvent<HTMLButtonElement>) {
    if (event.pointerType === "mouse" && event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    dragStart.current = {
      pointerId: event.pointerId,
      dx: layout.point.x - event.clientX,
      dy: layout.point.y - event.clientY,
    };
    setPlacing(true);
  }

  function moveDrag(event: ReactPointerEvent<HTMLButtonElement>) {
    const start = dragStart.current;
    if (!start || start.pointerId !== event.pointerId) return;
    const snapped = snapPoint(
      { x: event.clientX + start.dx, y: event.clientY + start.dy },
      frame,
      !event.altKey,
    );
    setDraft(placementOf(snapped.point, frame));
  }

  function endDrag(event: ReactPointerEvent<HTMLButtonElement>) {
    if (dragStart.current?.pointerId !== event.pointerId) return;
    dragStart.current = undefined;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  }

  function done() {
    const final = draft ?? chosen;
    if (final) {
      writeStoredPlacement(final);
      setStored(final);
    }
    setDraft(undefined);
    setPlacing(false);
  }

  function reset() {
    clearStoredPlacement();
    setStored(null);
    setDraft(undefined);
    setPlacing(false);
  }

  if (state.shown.length === 0) return null;

  const style: CSSProperties | undefined = positioned
    ? {
        left: offset.left !== undefined ? inset(offset.left, "left") : "auto",
        right: offset.right !== undefined ? inset(offset.right, "right") : "auto",
        top: offset.top !== undefined ? inset(offset.top, "top") : "auto",
        bottom: offset.bottom !== undefined ? inset(offset.bottom, "bottom") : "auto",
        alignItems: layout.alignItems,
        flexDirection: layout.flexDirection,
      }
    : undefined;

  const classes = ["toast-stack"];
  if (positioned) classes.push("positioned");
  if (layout.side === "left") classes.push("toast-stack-left");

  return createPortal(
    <div className={classes.join(" ")} style={style} role="region" aria-label="Notifications">
      {placing && (
        <div className="toast-placement">
          <span className="toast-placement-text">{placementHint(mac)}</span>
          <button className="toast-placement-button" onClick={done}>
            {DONE_LABEL}
          </button>
          <button className="toast-placement-button" onClick={reset}>
            {RESET_LABEL}
          </button>
        </div>
      )}
      <button
        className="toast-grip"
        title={MOVE_LABEL}
        aria-label={MOVE_LABEL}
        onPointerDown={startDrag}
        onPointerMove={moveDrag}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
        onClick={() => setPlacing(true)}
      >
        <Icon name="drag-drop" size="sm" />
      </button>
      {state.shown.map((toast) => (
        <ToastCard key={toast.id} toast={toast} onMenu={(picked, point) => setMenu({ toast: picked, point })} />
      ))}
      {menu && (
        <ToastMenu
          toast={menu.toast}
          point={menu.point}
          onClose={() => setMenu(undefined)}
          onMove={() => setPlacing(true)}
          onReset={reset}
        />
      )}
    </div>,
    document.body,
  );
}
