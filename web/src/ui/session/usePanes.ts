import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { SessionPlace } from "../../state/sessions";
import {
  arrangementStorage,
  closePane,
  focusPane,
  moveTabToPane,
  moveToOtherPane,
  nudgeTab,
  panesKey,
  readArrangement,
  reconcileArrangement,
  resizeSplit,
  reorderTab,
  showTab,
  singlePane,
  splitPane,
  writeArrangement,
  type Arrangement,
  type PaneAxis,
  type TabKey,
} from "../../state/panes";

export type PanesOf = Arrangement & {
  key: string | undefined;
  split: (axis: PaneAxis, key?: TabKey) => void;
  close: (paneId: string) => void;
  focus: (paneId: string) => void;
  resize: (splitId: string, ratio: number) => void;
  reorder: (paneId: string, from: number, to: number) => void;
  move: (key: TabKey, targetPaneId: string, index?: number) => void;
  moveOther: (key: TabKey) => void;
  show: (key: TabKey) => void;
  nudge: (key: TabKey, delta: number) => void;
};

export function usePanes(place: SessionPlace | undefined, tabs: readonly TabKey[]): PanesOf {
  const key = place ? panesKey(place.runtime, place.environment, place.session) : undefined;
  const [kept, setKept] = useState<Record<string, Arrangement>>({});
  const written = useRef<Record<string, string>>({});
  const stored = key ? (kept[key] ?? readArrangement(arrangementStorage(), key)) : undefined;
  const signature = tabs.join("\n");
  const current = useMemo(
    () => reconcileArrangement(stored ?? singlePane(), tabs),
    [key, stored, signature],
  );
  const latest = useRef(current);
  latest.current = current;

  useEffect(() => {
    if (!key) return;
    const text = JSON.stringify(current);
    if (written.current[key] === text) return;
    written.current[key] = text;
    writeArrangement(arrangementStorage(), key, current);
    setKept((previous) => (previous[key] === current ? previous : { ...previous, [key]: current }));
  }, [key, current]);

  const update = useCallback(
    (change: (arrangement: Arrangement) => Arrangement) => {
      if (!key) return;
      const next = change(latest.current);
      if (next === latest.current) return;
      latest.current = next;
      written.current[key] = JSON.stringify(next);
      writeArrangement(arrangementStorage(), key, next);
      setKept((previous) => ({ ...previous, [key]: next }));
    },
    [key],
  );

  const split = useCallback(
    (axis: PaneAxis, tabKey?: TabKey) => update((arrangement) => splitPane(arrangement, axis, tabKey)),
    [update],
  );
  const close = useCallback((paneId: string) => update((arrangement) => closePane(arrangement, paneId)), [update]);
  const focus = useCallback((paneId: string) => update((arrangement) => focusPane(arrangement, paneId)), [update]);
  const resize = useCallback(
    (splitId: string, ratio: number) => update((arrangement) => resizeSplit(arrangement, splitId, ratio)),
    [update],
  );
  const reorder = useCallback(
    (paneId: string, from: number, to: number) => update((arrangement) => reorderTab(arrangement, paneId, from, to)),
    [update],
  );
  const move = useCallback(
    (tabKey: TabKey, targetPaneId: string, index?: number) =>
      update((arrangement) => moveTabToPane(arrangement, tabKey, targetPaneId, index)),
    [update],
  );
  const moveOther = useCallback(
    (tabKey: TabKey) => update((arrangement) => moveToOtherPane(arrangement, tabKey)),
    [update],
  );
  const show = useCallback((tabKey: TabKey) => update((arrangement) => showTab(arrangement, tabKey)), [update]);
  const nudge = useCallback(
    (tabKey: TabKey, delta: number) => update((arrangement) => nudgeTab(arrangement, tabKey, delta)),
    [update],
  );

  return useMemo(
    () => ({ ...current, key, split, close, focus, resize, reorder, move, moveOther, show, nudge }),
    [current, key, split, close, focus, resize, reorder, move, moveOther, show, nudge],
  );
}
