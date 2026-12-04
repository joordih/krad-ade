import { useEffect, useRef } from "react";
import { dialogs } from "../../state/dialogs";
import {
  isTextEntry,
  NEW_CHAT_EVENT,
  shortcutFor,
  SPLIT_PANE_EVENT,
  tabSlotFor,
  TOGGLE_PANEL_EVENT,
} from "../../state/keymap";
import { openSidePanel } from "../../state/sidePanel";
import type { ShellSectionView } from "./shellViews";

export type GlobalShortcuts = {
  enabled: boolean;
  mac: boolean;
  paletteOpen: boolean;
  onPalette: () => void;
  onQuickOpen: () => void;
  onDismiss: () => void;
  onJump: () => void;
  onNewSession: () => void;
  onSidebar: () => void;
  onSettings: () => void;
  onView: (view: ShellSectionView) => void;
  onTab: (slot: number) => void;
  onInbox: () => void;
  onTextLarger: () => void;
  onTextSmaller: () => void;
  onTextReset: () => void;
  onNavigateBack: () => void;
  onNavigateForward: () => void;
};

export function useGlobalShortcuts(shortcuts: GlobalShortcuts): void {
  const latest = useRef(shortcuts);
  latest.current = shortcuts;

  useEffect(() => {
    const pressed = (event: KeyboardEvent) => {
      const current = latest.current;
      if (!current.enabled || dialogs.snapshot().current) return;
      const editable = isTextEntry(event.target);
      if (!editable) {
        const slot = tabSlotFor(event);
        if (slot !== undefined) {
          event.preventDefault();
          current.onTab(slot);
          return;
        }
      }
      const action = shortcutFor(event, current.mac, editable);
      if (!action) return;
      switch (action) {
        case "palette":
          event.preventDefault();
          current.onPalette();
          return;
        case "quick-open":
          event.preventDefault();
          current.onQuickOpen();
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
        case "settings":
          event.preventDefault();
          current.onSettings();
          return;
        case "notes":
        case "kraddies":
        case "review":
        case "cloud":
        case "variants":
        case "archive":
          event.preventDefault();
          current.onView(action);
          return;
        case "toggle-panel":
          event.preventDefault();
          dispatchEvent(new Event(TOGGLE_PANEL_EVENT));
          return;
        case "toggle-sidebar":
          event.preventDefault();
          current.onSidebar();
          return;
        case "attention-inbox":
          event.preventDefault();
          current.onInbox();
          return;
        case "find-in-files":
          event.preventDefault();
          openSidePanel("search");
          return;
        case "toggle-activity":
          event.preventDefault();
          openSidePanel("changes");
          return;
        case "split-pane":
          event.preventDefault();
          dispatchEvent(new Event(SPLIT_PANE_EVENT));
          return;
        case "new-chat":
          event.preventDefault();
          dispatchEvent(new Event(NEW_CHAT_EVENT));
          return;
        case "text-larger":
          event.preventDefault();
          current.onTextLarger();
          return;
        case "text-smaller":
          event.preventDefault();
          current.onTextSmaller();
          return;
        case "text-reset":
          event.preventDefault();
          current.onTextReset();
          return;
        case "navigate-back":
          event.preventDefault();
          current.onNavigateBack();
          return;
        case "navigate-forward":
          event.preventDefault();
          current.onNavigateForward();
          return;
      }
    };
    addEventListener("keydown", pressed);
    return () => removeEventListener("keydown", pressed);
  }, []);
}
