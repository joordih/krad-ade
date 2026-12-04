import { useEffect, useState } from "react";
import { TOGGLE_PANEL_EVENT } from "../../state/keymap";
import { SIDE_PANEL_EVENT, sidePanelRequest } from "../../state/sidePanel";
import { filesToggleHint, isMacPlatform, readFilesOpen, writeFilesOpen, writeSideSection } from "./filesToggle";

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

  useEffect(() => {
    const opened = (event: Event) => {
      const section = sidePanelRequest(event);
      if (!section) return;
      writeSideSection(localStorage, section);
      if (wide) setWide(true);
      else setSheet(true);
    };
    addEventListener(SIDE_PANEL_EVENT, opened);
    return () => removeEventListener(SIDE_PANEL_EVENT, opened);
  }, [wide]);

  return {
    shown: wide ? open : sheet,
    hint: filesToggleHint(MAC),
    toggle,
    close: () => (wide ? setWide(false) : setSheet(false)),
  };
}
