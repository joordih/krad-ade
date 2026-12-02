import { useEffect, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import type { ToastLifetime } from "../../protocol/ToastLifetime";
import { lifetimeOf, toasts, type Toast, type ToastLevel } from "../../state/toasts";
import { Icon } from "../primitives/Icon";

const TICK_MS = 250;
const DISMISS_LABEL = "Dismiss notification";

const ICONS: Record<ToastLevel, string> = {
  info: "information-circle",
  success: "checkmark-circle-02",
  warning: "alert-02",
  error: "alert-circle",
};

function ToastCard({ toast }: { toast: Toast }) {
  const alert = toast.level === "warning" || toast.level === "error";
  return (
    <div
      className={`toast toast-${toast.level}`}
      role={alert ? "alert" : "status"}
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
      <button className="toast-close" title={DISMISS_LABEL} aria-label={DISMISS_LABEL} onClick={() => toasts.dismiss(toast.id)}>
        <Icon name="cancel-01" size="sm" />
      </button>
    </div>
  );
}

export function ToastStack({ lifetime }: { lifetime?: ToastLifetime }) {
  const state = useSyncExternalStore(toasts.subscribe, toasts.snapshot);

  useEffect(() => {
    const timer = window.setInterval(() => toasts.expire(Date.now(), lifetimeOf(lifetime)), TICK_MS);
    return () => window.clearInterval(timer);
  }, [lifetime]);

  if (state.shown.length === 0) return null;
  return createPortal(
    <div className="toast-stack" role="region" aria-label="Notifications">
      {state.shown.map((toast) => (
        <ToastCard key={toast.id} toast={toast} />
      ))}
    </div>,
    document.body,
  );
}
