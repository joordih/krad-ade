import { useEffect, useState } from "react";
import { TOGGLE_PANEL_EVENT } from "../../state/keymap";
import { filesToggleHint, isMacPlatform, readFilesOpen, writeFilesOpen } from "./filesToggle";

export type FilesPanel = { shown: boolean; hint: string; toggle: () => void; close: () => void };

const MAC = isMacPlatform(navigator.platform);

export function useFilesPanel(wide: boolean): FilesPanel {
  const [open, setOpen] = useState(() => readFilesOpen(localStorage));
  const [sheet, setSheet] = useState(false);

  const setWide = (next: boolean) => {
    writeFilesOpen(localStorage, next);
    setOpen(next);
  };
  const toggle = () => (wide ? setWide(!open) : setSheet((shown) => !shown));

  useEffect(() => {
    const pressed = () => toggle();
    addEventListener(TOGGLE_PANEL_EVENT, pressed);
    return () => removeEventListener(TOGGLE_PANEL_EVENT, pressed);
  });

  return {
    shown: wide ? open : sheet,
    hint: filesToggleHint(MAC),
    toggle,
    close: () => (wide ? setWide(false) : setSheet(false)),
  };
}
