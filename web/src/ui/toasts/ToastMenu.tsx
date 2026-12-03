import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { createPortal } from "react-dom";
import { pushToast, toastMenuItems, toasts, type Toast, type ToastMenuAction } from "../../state/toasts";
import { Icon } from "../primitives/Icon";

const MENU_EDGE = 8;

export type ToastMenuPoint = { x: number; y: number };

export function ToastMenu({
  toast,
  point,
  onClose,
  onMove,
  onReset,
}: {
  toast: Toast;
  point: ToastMenuPoint;
  onClose: () => void;
  onMove: () => void;
  onReset: () => void;
}) {
  const menu = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState(point);

  useLayoutEffect(() => {
    const element = menu.current;
    if (!element) return;
    const rect = element.getBoundingClientRect();
    setPosition({
      x: Math.max(MENU_EDGE, Math.min(point.x, window.innerWidth - rect.width - MENU_EDGE)),
      y: Math.max(MENU_EDGE, Math.min(point.y, window.innerHeight - rect.height - MENU_EDGE)),
    });
  }, [point]);

  useEffect(() => {
    const outside = (event: PointerEvent) => {
      if (!menu.current?.contains(event.target as Node | null)) onClose();
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    addEventListener("pointerdown", outside);
    addEventListener("keydown", escape);
    return () => {
      removeEventListener("pointerdown", outside);
      removeEventListener("keydown", escape);
    };
  }, [onClose]);

  async function copy() {
    try {
      await navigator.clipboard.writeText(toast.text);
    } catch {
      pushToast({ level: "error", text: "The notification could not be copied." });
    }
  }

  function pick(action: ToastMenuAction) {
    if (action === "copy") void copy();
    else if (action === "dismiss") toasts.dismiss(toast.id);
    else if (action === "dismiss-all") toasts.clear();
    else if (action === "move") onMove();
    else onReset();
    onClose();
  }

  const style = { left: position.x, top: position.y } as CSSProperties;

  return createPortal(
    <div ref={menu} className="toast-menu" style={style} role="menu" aria-label="Notification actions">
      {toastMenuItems().map((item) => (
        <button
          key={item.action}
          className="toast-menu-item"
          type="button"
          role="menuitem"
          onClick={() => pick(item.action)}
        >
          <Icon name={item.icon} size="sm" tone="muted" />
          <span>{item.label}</span>
        </button>
      ))}
    </div>,
    document.body,
  );
}
