import { useEffect, useRef } from "react";
import { dialogs } from "../../state/dialogs";
import { isTextEntry, shortcutFor, TOGGLE_PANEL_EVENT } from "../../state/keymap";

export type GlobalShortcuts = {
  enabled: boolean;
  mac: boolean;
  paletteOpen: boolean;
  onPalette: () => void;
  onDismiss: () => void;
  onJump: () => void;
  onNewSession: () => void;
  onSidebar: () => void;
};

export function useGlobalShortcuts(shortcuts: GlobalShortcuts): void {
  const latest = useRef(shortcuts);
  latest.current = shortcuts;

  useEffect(() => {
    const pressed = (event: KeyboardEvent) => {
      const current = latest.current;
      if (!current.enabled || dialogs.snapshot().current) return;
      const action = shortcutFor(event, current.mac, isTextEntry(event.target));
      if (!action) return;
      switch (action) {
        case "palette":
        case "quick-open":
          event.preventDefault();
          current.onPalette();
          return;
        case "dismiss":
          if (!current.paletteOpen) return;
          event.preventDefault();
          current.onDismiss();
          return;
        case "next-attention":
          event.preventDefault();
          current.onJump();
          return;
        case "new-session":
          event.preventDefault();
          current.onNewSession();
          return;
        case "toggle-panel":
          event.preventDefault();
          dispatchEvent(new Event(TOGGLE_PANEL_EVENT));
          return;
        case "toggle-sidebar":
          event.preventDefault();
          current.onSidebar();
          return;
      }
    };
    addEventListener("keydown", pressed);
    return () => removeEventListener("keydown", pressed);
  }, []);
}
