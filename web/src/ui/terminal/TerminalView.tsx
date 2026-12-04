import { FitAddon, Terminal, type IDisposable, type ILink } from "ghostty-web";
import { useEffect, useRef, useState } from "react";
import type { AgentRef } from "../../protocol/AgentRef";
import type { Command } from "../../protocol/Command";
import type { AppStore, RuntimeKey } from "../../state/store";
import { Icon } from "../primitives/Icon";
import { sendCommand, warn } from "../primitives/send";
import { loadGhostty, lookOf } from "./ghostty";
import { CTRL_KEY, EXTRA_KEYS, gridOf, withStickyCtrl } from "./termKeys";
import {
  CLEAR_SEQUENCE,
  clampTerminalFont,
  DEFAULT_TERMINAL_FONT,
  INTERRUPT_SEQUENCE,
  isTerminalSearchShortcut,
  readTerminalFont,
  terminalFontPercent,
  writeTerminalFont,
  zoomTerminalFont,
} from "./terminalActions";
import { externalUrl, fileLinksIn, linkAt, openExternal, resolveFileLink, webLinksIn } from "./terminalLinks";
import { pasteTerminal } from "./terminalClipboard";
import { TerminalContextMenu } from "./TerminalContextMenu";
import { TerminalCopyLayer } from "./TerminalCopyLayer";
import { TerminalSearch } from "./TerminalSearch";
import { TerminalToolbar } from "./TerminalToolbar";
import type { TerminalMenuAction } from "./terminalMenu";
import { useTerminalCopyMode } from "./useTerminalCopyMode";

const SCROLLBACK = 20_000;
const encoder = new TextEncoder();
const NOT_REACHED = "This runtime is not reached yet.";
const NOT_AVAILABLE = "This terminal is not available on its runtime.";
const CANT_START = "The terminal could not start in this browser.";

function writeCommand(terminal: AgentRef, text: string): Command {
  return { area: "terminal", verb: "write", terminal, bytes: Array.from(encoder.encode(text)), by: "user" };
}

export function TerminalView({
  store,
  runtime,
  terminal,
  wide,
  root,
  onOpenPath,
}: {
  store: AppStore;
  runtime: RuntimeKey;
  terminal: AgentRef;
  wide: boolean;
  root?: string | null;
  onOpenPath?: (path: string, line: number) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const shell = useRef<HTMLDivElement>(null);
  const emulator = useRef<Terminal | undefined>(undefined);
  const fitAddon = useRef<FitAddon | undefined>(undefined);
  const baseFont = useRef(DEFAULT_TERMINAL_FONT);
  const ctrl = useRef(false);
  const rootPath = useRef(root);
  const openFile = useRef(onOpenPath);
  const [ready, setReady] = useState<Terminal>();
  const [fontSize, setFontSize] = useState<number | undefined>(() => readTerminalFont(localStorage));
  const font = useRef(fontSize);
  const [searchOpen, setSearchOpen] = useState(false);
  const [sticky, setSticky] = useState(false);
  const [problem, setProblem] = useState<string>();
  const [menu, setMenu] = useState<{ x: number; y: number }>();
  const { copy, start: enterCopyMode, stop: exitCopyMode, copySelection } = useTerminalCopyMode({ shell, emulator, searchOpen });
  const environment = terminal.environment;
  const id = terminal.terminal;
  rootPath.current = root;
  openFile.current = onOpenPath;
  font.current = fontSize;

  useEffect(() => {
    const client = store.client(runtime);
    if (!client) {
      setProblem(NOT_REACHED);
      return;
    }
    const ref: AgentRef = { environment, terminal: id };
    let disposed = false;
    let fit: FitAddon | undefined;
    let term: Terminal | undefined;
    let observer: ResizeObserver | undefined;
    let offData: IDisposable | undefined;
    let offResize: IDisposable | undefined;
    let offStatus: (() => void) | undefined;
    let offClick: (() => void) | undefined;
    let replaying = false;

    const write = (text: string) => {
      if (text) sendCommand(store, runtime, writeCommand(ref, text));
    };
    const resize = (cols: number, rows: number) => {
      const metrics = term?.renderer?.getMetrics();
      sendCommand(store, runtime, {
        area: "terminal",
        verb: "resize",
        terminal: ref,
        size: gridOf(cols, rows, metrics?.width ?? 0, metrics?.height ?? 0),
      });
    };
    const watch = () => {
      void client
        .watchTerminal(ref, (bytes) => {
          replaying = true;
          try {
            term?.write(bytes);
          } finally {
            replaying = false;
          }
        })
        .catch((error: unknown) => {
          if (!disposed) setProblem(NOT_AVAILABLE);
          warn(error);
        });
    };

    const openLinked = (path: string, line: number) => {
      openFile.current?.(resolveFileLink(rootPath.current, path), line);
    };

    const linksOn = (text: string, row: number): ILink[] => {
      const links: ILink[] = [];
      for (const link of fileLinksIn(text)) {
        links.push({
          text: link.text,
          range: { start: { x: link.start, y: row }, end: { x: link.end, y: row } },
          activate: () => openLinked(link.path, link.line),
        });
      }
      for (const link of webLinksIn(text)) {
        links.push({
          text: link.text,
          range: { start: { x: link.start, y: row }, end: { x: link.end, y: row } },
          activate: () => openExternal(link.text),
        });
      }
      return links;
    };

    void (async () => {
      try {
        const ghostty = await loadGhostty();
        await document.fonts.ready;
        const element = host.current;
        if (disposed || !element) return;
        const look = lookOf(element);
        baseFont.current = look.fontSize;
        term = new Terminal({
          fontFamily: look.fontFamily,
          fontSize: font.current ?? look.fontSize,
          theme: look.theme,
          cursorBlink: true,
          scrollback: SCROLLBACK,
          ghostty,
        });
        emulator.current = term;
        term.open(element);
        fit = new FitAddon();
        term.loadAddon(fit);
        fitAddon.current = fit;
        fit.fit();
        if (font.current === undefined) setFontSize(look.fontSize);
        offResize = term.onResize(({ cols, rows }) => resize(cols, rows));
        offData = term.onData((text) => {
          if (replaying) return;
          const sent = withStickyCtrl(text, ctrl.current);
          if (ctrl.current && text.length > 0) {
            ctrl.current = false;
            setSticky(false);
          }
          write(sent);
        });
        term.registerLinkProvider({
          provideLinks: (row, callback) => {
            const line = term?.buffer.active.getLine(row);
            if (!line) {
              callback(undefined);
              return;
            }
            const links = linksOn(line.translateToString(true), row);
            callback(links.length > 0 ? links : undefined);
          },
        });
        const onClick = (event: MouseEvent) => {
          const current = term;
          if (!current || current.hasSelection()) return;
          const canvas = element.querySelector<HTMLCanvasElement>("canvas");
          const metrics = current.renderer?.getMetrics();
          if (!canvas || !metrics || metrics.width <= 0 || metrics.height <= 0) return;
          const rect = canvas.getBoundingClientRect();
          const column = Math.floor((event.clientX - rect.left) / metrics.width);
          const row = Math.floor((event.clientY - rect.top) / metrics.height);
          if (column < 0 || row < 0 || column >= current.cols || row >= current.rows) return;
          const scrollback = current.getScrollbackLength();
          const absolute = scrollback - Math.floor(current.getViewportY()) + row;
          const line = current.buffer.active.getLine(absolute);
          if (!line) return;
          const text = line.translateToString(true);
          const file = linkAt(fileLinksIn(text), column);
          if (file) {
            event.preventDefault();
            event.stopPropagation();
            openLinked(file.path, file.line);
            return;
          }
          const web = linkAt(webLinksIn(text), column);
          const url = web ? externalUrl(web.text) : undefined;
          if (url) {
            event.preventDefault();
            event.stopPropagation();
            openExternal(url);
          }
        };
        element.addEventListener("click", onClick, true);
        offClick = () => element.removeEventListener("click", onClick, true);
        observer = new ResizeObserver(() => fit?.fit());
        observer.observe(element);
        setReady(term);
        resize(term.cols, term.rows);
        watch();
        offStatus = client.onStatus((status) => {
          if (status.status === "open") watch();
        });
      } catch (error) {
        warn(error);
        if (!disposed) setProblem(CANT_START);
      }
    })();

    return () => {
      disposed = true;
      offStatus?.();
      offResize?.dispose();
      offData?.dispose();
      offClick?.();
      observer?.disconnect();
      client.unwatchTerminal(ref);
      term?.dispose();
      emulator.current = undefined;
      fitAddon.current = undefined;
      setReady(undefined);
    };
  }, [store, runtime, environment, id]);

  useEffect(() => {
    const element = shell.current;
    if (!element) return;
    const onKey = (event: KeyboardEvent) => {
      if (!isTerminalSearchShortcut(event)) return;
      event.preventDefault();
      event.stopPropagation();
      exitCopyMode();
      setSearchOpen((open) => !open);
    };
    element.addEventListener("keydown", onKey, true);
    return () => element.removeEventListener("keydown", onKey, true);
  }, []);

  useEffect(() => {
    if (!searchOpen && !copy) emulator.current?.focus();
  }, [searchOpen, copy]);

  const press = (data: string) => {
    emulator.current?.focus();
    sendCommand(store, runtime, writeCommand(terminal, data));
  };

  const toggleCtrl = () => {
    ctrl.current = !ctrl.current;
    setSticky(ctrl.current);
    emulator.current?.focus();
  };

  function runMenu(action: TerminalMenuAction) {
    setMenu(undefined);
    switch (action) {
      case "copy":
        copySelection();
        break;
      case "paste":
        void pasteTerminal(emulator.current);
        break;
      case "selectAll":
        emulator.current?.selectAll();
        break;
      case "clear":
        clear();
        break;
      case "find":
        exitCopyMode();
        setSearchOpen(true);
        break;
      case "bottom":
        bottom();
        break;
      case "interrupt":
        interrupt();
        break;
      case "copyMode":
        if (copy) exitCopyMode();
        else enterCopyMode();
        break;
    }
  }

  function clear() {
    press(CLEAR_SEQUENCE);
  }

  function bottom() {
    emulator.current?.scrollToBottom();
    emulator.current?.focus();
  }

  function interrupt() {
    press(INTERRUPT_SEQUENCE);
    setSticky(false);
    ctrl.current = false;
  }

  function applyFont(next: number) {
    const size = clampTerminalFont(next);
    setFontSize(size);
    writeTerminalFont(localStorage, size);
    const term = emulator.current;
    if (!term) return;
    term.options.fontSize = size;
    fitAddon.current?.fit();
  }

  const percent = terminalFontPercent(fontSize ?? baseFont.current, baseFont.current);

  return (
    <div
      className="terminal"
      ref={shell}
      onContextMenu={(event) => {
        event.preventDefault();
        setMenu({ x: event.clientX, y: event.clientY });
      }}
    >
      <TerminalToolbar
        searchOpen={searchOpen}
        fontPercent={percent}
        onSearch={() => {
          exitCopyMode();
          setSearchOpen((open) => !open);
        }}
        onCopy={copySelection}
        onPaste={() => void pasteTerminal(emulator.current)}
        onClear={clear}
        onBottom={bottom}
        onZoomOut={() => applyFont(zoomTerminalFont(fontSize ?? baseFont.current, -1))}
        onZoomIn={() => applyFont(zoomTerminalFont(fontSize ?? baseFont.current, 1))}
        onResetFont={() => applyFont(baseFont.current)}
        onInterrupt={interrupt}
      />
      {searchOpen && (
        <TerminalSearch
          term={ready}
          onClose={() => {
            setSearchOpen(false);
            emulator.current?.focus();
          }}
        />
      )}
      <div className="terminal-host" ref={host}>
        <TerminalCopyLayer term={ready} mode={copy} />
      </div>
      {problem && <div className="terminal-problem error-text">{problem}</div>}
      {menu && (
        <TerminalContextMenu
          x={menu.x}
          y={menu.y}
          copyMode={copy !== undefined}
          hasSelection={ready?.hasSelection() ?? false}
          onAction={runMenu}
          onClose={() => {
            setMenu(undefined);
            emulator.current?.focus();
          }}
        />
      )}
      {!wide && (
        <div className="terminal-keys">
          {EXTRA_KEYS.map((extra) => (
            <button key={extra.key} className="terminal-key" title={extra.label} aria-label={extra.label} onClick={() => press(extra.data)}>
              {extra.icon ? <Icon name={extra.icon} size="sm" /> : extra.label}
            </button>
          ))}
          <button
            className={sticky ? "terminal-key on" : "terminal-key"}
            title="Send the next key with Ctrl"
            aria-pressed={sticky}
            onClick={toggleCtrl}
          >
            {CTRL_KEY.label}
          </button>
        </div>
      )}
    </div>
  );
}
