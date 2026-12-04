import { useState } from "react";
import type { FileOpening } from "../../protocol/FileOpening";
import type { FileView } from "../../protocol/FileView";
import {
  closeFileTab,
  fileTabsKey,
  hideFileTabs,
  NO_FILE_TABS,
  openFileTab,
  pinFileTab,
  readFileTabs,
  showFileTab,
  writeFileTabs,
  type FileTabs,
} from "../../state/fileTabs";
import type { SessionPlace } from "../../state/sessions";

export type FileTabsOf = FileTabs & {
  key: string | undefined;
  open: (path: string, view: FileView, opening: FileOpening) => void;
  pin: (id: string) => void;
  show: (id: string) => void;
  hide: () => void;
  close: (id: string) => void;
};

export function useFileTabs(place: SessionPlace | undefined): FileTabsOf {
  const key = place ? fileTabsKey(place.runtime, place.environment, place.session) : undefined;
  const [kept, setKept] = useState<Record<string, FileTabs>>({});
  const current = key ? (kept[key] ?? readFileTabs(localStorage, key)) : NO_FILE_TABS;

  const update = (change: (state: FileTabs) => FileTabs) => {
    if (!key) return;
    const next = change(current);
    if (next === current) return;
    writeFileTabs(localStorage, key, next);
    setKept((previous) => ({ ...previous, [key]: next }));
  };

  return {
    ...current,
    key,
    open: (path, view, opening) => update((state) => openFileTab(state, path, view, opening)),
    pin: (id) => update((state) => pinFileTab(state, id)),
    show: (id) => update((state) => showFileTab(state, id)),
    hide: () => update(hideFileTabs),
    close: (id) => update((state) => closeFileTab(state, id)),
  };
}
