import type { Terminal } from "ghostty-web";
import { useEffect, useState, type RefObject } from "react";
import { copyTerminalText } from "./terminalClipboard";
import { copyActionFor, copyText, moveCopyCursor, startCopyMode, type CopyMode } from "./terminalCopyMode";
import { scrollForRow, viewportRow } from "./terminalFind";

function bufferLines(term: Terminal): string[] {
  const buffer = term.buffer.active;
  const lines: string[] = [];
  for (let row = 0; row < buffer.length; row += 1) lines.push(buffer.getLine(row)?.translateToString(true) ?? "");
  return lines;
}

export function useTerminalCopyMode({
  shell,
  emulator,
  searchOpen,
}: {
  shell: RefObject<HTMLDivElement | null>;
  emulator: RefObject<Terminal | undefined>;
  searchOpen: boolean;
}) {
  const [copy, setCopy] = useState<CopyMode>();
  const [, setScrollTick] = useState(0);
  const active = copy !== undefined;

  useEffect(() => {
    if (!active) return;
    const term = emulator.current;
    if (!term) return;
    const off = term.onScroll(() => setScrollTick((tick) => tick + 1));
    return () => off.dispose();
  }, [active, emulator]);

  useEffect(() => {
    if (!copy || searchOpen) return;
    const element = shell.current;
    const term = emulator.current;
    if (!element || !term) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.metaKey || event.ctrlKey || event.altKey) return;
      event.preventDefault();
      event.stopPropagation();
      const action = copyActionFor(event);
      if (!action) return;
      if (action === "exit") {
        setCopy(undefined);
        term.focus();
        return;
      }
      if (action === "copy") {
        void copyTerminalText(copyText(copy, bufferLines(term)));
        return;
      }
      const next = moveCopyCursor(copy, action, {
        rows: term.getScrollbackLength() + term.rows,
        columns: term.cols,
        pageSize: Math.max(1, term.rows - 1),
      });
      setCopy(next);
      const viewport = viewportRow(next.cursor.row, term.getScrollbackLength(), term.getViewportY());
      if (viewport < 0 || viewport >= term.rows) {
        term.scrollToLine(scrollForRow(next.cursor.row, term.getScrollbackLength(), term.rows));
      }
    };
    element.addEventListener("keydown", onKey, true);
    return () => element.removeEventListener("keydown", onKey, true);
  }, [copy, searchOpen, shell, emulator]);

  function start() {
    const term = emulator.current;
    if (!term) return;
    const top = Math.max(0, term.getScrollbackLength() - Math.floor(term.getViewportY()));
    setCopy(startCopyMode(top, 0));
    term.focus();
  }

  function stop() {
    setCopy(undefined);
    emulator.current?.focus();
  }

  function copySelection() {
    void copyTerminalText(emulator.current?.getSelection() ?? "");
  }

  return { copy, start, stop, copySelection };
}
