import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { MenuItem } from "../primitives/Menu";
import { placePopover } from "../primitives/menuPlacement";
import { terminalMenu, type TerminalMenuAction } from "./terminalMenu";

const TITLE = "Terminal actions";
const MENU_EDGE_TOKEN = "--krad-web-menu-edge";

function menuEdge(): number {
  const parsed = Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue(MENU_EDGE_TOKEN));
  return Number.isFinite(parsed) ? parsed : 0;
}

export function TerminalContextMenu({
  x,
  y,
  copyMode,
  hasSelection,
  onAction,
  onClose,
}: {
  x: number;
  y: number;
  copyMode: boolean;
  hasSelection: boolean;
  onAction: (action: TerminalMenuAction) => void;
  onClose: () => void;
}) {
  const surface = useRef<HTMLDivElement>(null);
  const [box, setBox] = useState<{ top: number; left: number; maxHeight: number }>();

  useLayoutEffect(() => {
    const menu = surface.current;
    if (!menu) return;
    const place = () => {
      const spot = placePopover(
        { top: y, left: x, width: 0, height: 0 },
        { width: menu.offsetWidth, height: menu.offsetHeight },
        { width: window.innerWidth, height: window.innerHeight },
        "below-start",
        0,
        menuEdge(),
      );
      setBox(spot);
    };
    place();
    window.addEventListener("resize", place);
    return () => window.removeEventListener("resize", place);
  }, [x, y]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return createPortal(
    <>
      <button className="menu-scrim" aria-label="Close" onClick={onClose} />
      <div
        ref={surface}
        className="menu popover below-start terminal-menu"
        role="menu"
        aria-label={TITLE}
        style={{
          position: "fixed",
          top: box?.top ?? y,
          left: box?.left ?? x,
          maxHeight: box?.maxHeight,
          visibility: box ? "visible" : "hidden",
        }}
      >
        <div className="menu-list">
          {terminalMenu(copyMode, hasSelection).map((entry) => (
            <MenuItem key={entry.action} label={entry.label} disabled={entry.disabled} onPick={() => onAction(entry.action)} />
          ))}
        </div>
      </div>
    </>,
    document.body,
  );
}
