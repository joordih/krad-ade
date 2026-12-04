import { describe, expect, it } from "vitest";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { Session } from "../protocol/Session";
import type { TerminalGroup } from "../protocol/TerminalGroup";
import type { TerminalNode } from "../protocol/TerminalNode";
import { EMPTY_VIEW } from "./runtimeView";
import {
  absoluteFilePath,
  activeEntry,
  clamped,
  commandEntries,
  EMPTY_PALETTE_STATE,
  entryScore,
  fileEntries,
  filterEntries,
  groupEntries,
  moved,
  paletteEntries,
  paletteRows,
  PALETTE_FILE_LIMIT,
  PALETTE_RECENT_KEY,
  PALETTE_RECENT_LIMIT,
  parsePaletteQuery,
  parseRecent,
  readRecent,
  relativeFilePath,
  rememberRecent,
  resetPalette,
  sessionEntries,
  tabEntries,
  typed,
  withRecents,
  writeRecent,
  type PaletteEntry,
} from "./palette";
import type { AppState } from "./store";

function node(id: number, title: string, extra: Partial<TerminalNode> = {}): TerminalNode {
  return { id, title, state: "Idle", text_scale: 1, kind: "Terminal", ...extra };
}

function session(id: number, name: string, group: number | null, nodes: TerminalNode[]): Session {
  const tiles = nodes.map((item) => ({ id: item.id, share: 1 }));
  return {
    id,
    group,
    name,
    tabs: { tabs: [{ id: 1, name: "Tab", arrangement: "Max", tiles, main_ratio: 1 }], active: 1, next_tab: 2 },
    panes: { panes: [], root: { pane: 0 }, next_id: 1 },
    last_chat: null,
  };
}

function group(id: number, name: string): TerminalGroup {
  return { id, name, root: "/work" };
}

function environment(name: string, nodes: TerminalNode[], sessions: Session[], groups: TerminalGroup[]): EnvironmentData {
  return { name, nodes, meta: {}, next_id: 100, title: null, groups, sessions } as EnvironmentData;
}

function stateOf(environments: EnvironmentData[]): AppState {
  return { status: { status: "open" }, views: { local: { ...EMPTY_VIEW, environments } } } as unknown as AppState;
}

function entry(id: string, title: string, extra: Partial<PaletteEntry> = {}): PaletteEntry {
  return { id, section: "sessions", title, icon: "layers-01", action: { kind: "command", command: "new-session" }, ...extra };
}

const alpha = node(1, "Chat", { kind: "Chat" });
const beta = node(2, "Shell");
const gamma = node(3, "main.ts", { kind: "File", file: { path: "src/main.ts", pinned: false } });
const delta = node(4, "preview", { kind: "Extension", extension: { extension: "krad.preview", view: "main" } });

const local = stateOf([
  environment("main", [alpha, beta], [session(1, "Palette work", 1, [alpha, beta])], [group(1, "krad-ade")]),
  environment("scratch", [gamma], [session(2, "Scratch pad", null, [gamma])], []),
]);

describe("palette search", () => {
  it("ranks prefix matches before matches inside a title", () => {
    const entries = [entry("inside", "Open session"), entry("prefix", "Session list")];
    expect(filterEntries(entries, "session").map((item) => item.id)).toEqual(["prefix", "inside"]);
  });

  it("matches fuzzy subsequences and keywords", () => {
    const entries = [entry("fuzzy", "New session"), entry("other", "Toggle files", { keywords: ["chat", "agent"] })];
    expect(filterEntries(entries, "nss").map((item) => item.id)).toEqual(["fuzzy"]);
    expect(filterEntries(entries, "chat").map((item) => item.id)).toEqual(["other"]);
  });

  it("keeps insertion order for an empty query", () => {
    const entries = [entry("b", "Beta"), entry("a", "Alpha")];
    expect(filterEntries(entries, "")).toEqual(entries);
    expect(entries.every((item) => entryScore(item, "  ") === 0)).toBe(true);
  });

  it("drops entries that match nothing", () => {
    expect(filterEntries([entry("a", "Alpha")], "zzz")).toEqual([]);
  });
});

describe("palette grouping", () => {
  const entries: PaletteEntry[] = [
    ...commandEntries(),
    entry("s1", "Palette work"),
    { ...entry("t1", "main.ts"), section: "tabs" },
  ];

  it("keeps the commands, sessions, tabs order", () => {
    expect(groupEntries(entries, "").map((group) => group.section)).toEqual(["commands", "sessions", "tabs"]);
    expect(paletteRows(groupEntries(entries, "")).map((item) => item.id)).toEqual([
      "command/new-session",
      "command/next-attention",
      "command/toggle-panel",
      "command/review",
      "command/archive",
      "command/notes",
      "command/toggle-usage",
      "command/harness-health",
      "command/cloud",
      "command/variants",
      "command/kraddies",
      "command/settings",
      "command/attention-inbox",
      "command/find-in-files",
      "command/toggle-activity",
      "command/split-pane",
      "command/new-chat",
      "command/text-larger",
      "command/text-smaller",
      "command/text-reset",
      "command/navigate-back",
      "command/navigate-forward",
      "s1",
      "t1",
    ]);
  });

  it("drops empty sections after filtering", () => {
    const groups = groupEntries(entries, "palette");
    expect(groups.map((group) => group.section)).toEqual(["sessions"]);
    expect(activeEntry(groups, 0)?.id).toBe("s1");
    expect(activeEntry(groups, 9)).toBeUndefined();
  });
});

describe("palette navigation", () => {
  it("wraps up and down", () => {
    expect(moved(EMPTY_PALETTE_STATE, 1, 3).active).toBe(1);
    expect(moved({ query: "", active: 2 }, 1, 3).active).toBe(0);
    expect(moved(EMPTY_PALETTE_STATE, -1, 3).active).toBe(2);
    expect(moved({ query: "", active: 0 }, -2, 3).active).toBe(1);
    expect(moved(EMPTY_PALETTE_STATE, 1, 0).active).toBe(0);
  });

  it("resets on typing and clamps when results shrink", () => {
    expect(typed({ query: "", active: 2 }, "new")).toEqual({ query: "new", active: 0 });
    expect(clamped({ query: "new", active: 5 }, 2).active).toBe(1);
    expect(clamped({ query: "new", active: 1 }, 0).active).toBe(0);
    expect(resetPalette()).toEqual(EMPTY_PALETTE_STATE);
    expect(resetPalette()).not.toBe(EMPTY_PALETTE_STATE);
  });
});

describe("palette entries", () => {
  it("builds the command rows with shortcut hints", () => {
    const entries = commandEntries({ "new-session": "⌘T", "next-attention": "⌘⇧J", "toggle-panel": "⌥⌘B" });
    expect(entries.map((item) => item.title)).toEqual([
      "New session",
      "Next agent waiting for you",
      "Toggle files panel",
      "Review merge requests",
      "Open the group's Archive…",
      "Open the group's Notes…",
      "Toggle usage bar",
      "Harness health",
      "Cloud runners and sessions",
      "Compare variants",
      "Kraddies and automations",
      "Settings",
      "Toggle attention inbox",
      "Find in files",
      "Toggle activity",
      "Split pane",
      "New chat",
      "Larger text",
      "Smaller text",
      "Actual text size",
      "Go back",
      "Go forward",
    ]);
    expect(entries.map((item) => item.hint)).toEqual([
      "⌘T",
      "⌘⇧J",
      "⌥⌘B",
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
    ]);
    expect(entries[0]?.action).toEqual({ kind: "command", command: "new-session" });
    expect(entries[4]?.action).toEqual({ kind: "command", command: "archive" });
  });

  it("exposes the remaining desktop bindings in the command palette", () => {
    const entries = commandEntries({
      "attention-inbox": "⌥⌘A",
      "find-in-files": "⇧⌘F",
      "toggle-activity": "⇧⌘E",
      "split-pane": "⌘D",
      "new-chat": "⌥⌘N",
      "text-larger": "⌥⌘=",
      "text-smaller": "⌥⌘-",
      "text-reset": "⌥⌘0",
      "navigate-back": "⌃-",
      "navigate-forward": "⌃⇧-",
    });
    const commands = new Map(entries.map((item) => [item.action.kind === "command" ? item.action.command : "", item]));
    expect(commands.get("attention-inbox")?.hint).toBe("⌥⌘A");
    expect(commands.get("find-in-files")?.hint).toBe("⇧⌘F");
    expect(commands.get("toggle-activity")?.hint).toBe("⇧⌘E");
    expect(commands.get("split-pane")?.hint).toBe("⌘D");
    expect(commands.get("new-chat")?.hint).toBe("⌥⌘N");
    expect(commands.get("text-larger")?.hint).toBe("⌥⌘=");
    expect(commands.get("text-smaller")?.hint).toBe("⌥⌘-");
    expect(commands.get("text-reset")?.hint).toBe("⌥⌘0");
    expect(commands.get("navigate-back")?.hint).toBe("⌃-");
    expect(commands.get("navigate-forward")?.hint).toBe("⌃⇧-");
    expect(commands.get("new-chat")?.title).toBe("New chat");
    expect(commands.get("find-in-files")?.keywords).toContain("grep");
  });

  it("lists sessions across environments and marks cloud sessions", () => {
    const cloud = session(3, "Remote work", 1, []);
    cloud.cloud = { runner: "aws" } as unknown as Session["cloud"];
    const state = stateOf([
      environment("main", [alpha], [session(1, "Palette work", 1, [alpha])], [group(1, "krad-ade")]),
      environment("scratch", [gamma], [session(2, "Scratch pad", null, [gamma]), cloud], []),
    ]);
    const entries = sessionEntries(state);
    expect(entries.map((item) => item.title)).toEqual(["Palette work", "Scratch pad", "Remote work"]);
    expect(entries.map((item) => item.subtitle)).toEqual(["krad-ade · main", "scratch", "scratch · Cloud"]);
    expect(entries[0]?.action).toEqual({ kind: "session", runtime: "local", environment: "main", session: 1 });
  });

  it("lists the open tabs of the selected session with their glyphs", () => {
    const state = stateOf([
      environment("main", [alpha, beta, gamma, delta], [session(1, "Palette work", 1, [alpha, beta, gamma, delta])], [group(1, "krad-ade")]),
    ]);
    const selected = { runtime: "local", environment: "main", session: 1 };
    const entries = tabEntries(state, selected);
    expect(entries.map((item) => item.title)).toEqual(["Chat", "Shell", "main.ts", "preview"]);
    expect(entries.map((item) => item.icon)).toEqual(["bubble-chat", "computer-terminal-01", "file-01", "plug-socket"]);
    expect(entries[0]?.action).toEqual({ kind: "tab", runtime: "local", environment: "main", session: 1, terminal: 1 });
    expect(tabEntries(state, undefined)).toEqual([]);
  });

  it("filters files by relative path and opens the absolute path", () => {
    const files = fileEntries(["src/main.ts", "README.md", "src/app/main.ts"], "/work/repo");
    expect(files.map((item) => item.title)).toEqual(["src/main.ts", "README.md", "src/app/main.ts"]);
    expect(files[0]?.subtitle).toBe("src");
    expect(files[1]?.subtitle).toBeUndefined();
    expect(files[0]?.action).toEqual({ kind: "file", path: "/work/repo/src/main.ts" });
    expect(filterEntries(files, "app/main").map((item) => item.title)).toEqual(["src/app/main.ts"]);
    expect(filterEntries(files, "readme").map((item) => item.title)).toEqual(["README.md"]);
    expect(absoluteFilePath("/work/repo", "src/main.ts")).toBe("/work/repo/src/main.ts");
    expect(absoluteFilePath("/work/repo", "/other/main.ts")).toBe("/other/main.ts");
    expect(relativeFilePath("/work/repo/src/main.ts", "/work/repo")).toBe("src/main.ts");
    expect(relativeFilePath("/other/main.ts", "/work/repo")).toBe("/other/main.ts");
  });

  it("parses scoping prefixes and keeps the quick-open fallback", () => {
    expect(parsePaletteQuery(">open settings")).toEqual({ scope: "commands", query: "open settings", explicit: true });
    expect(parsePaletteQuery("@palette")).toEqual({ scope: "sessions", query: "palette", explicit: true });
    expect(parsePaletteQuery("?src")).toEqual({ scope: "files", query: "src", explicit: true });
    expect(parsePaletteQuery("plain")).toEqual({ scope: "all", query: "plain", explicit: false });
    expect(parsePaletteQuery("", "files")).toEqual({ scope: "files", query: "", explicit: false });
  });

  it("limits groups to the scoped sections and caps files", () => {
    const files = Array.from({ length: PALETTE_FILE_LIMIT + 5 }, (_, index) => `src/file-${index}.ts`);
    const entries = [...commandEntries(), entry("s1", "Session"), { ...entry("t1", "Tab"), section: "tabs" as const }, ...fileEntries(files, "/work")];
    expect(groupEntries(entries, "", "files").map((group) => group.section)).toEqual(["files"]);
    expect(groupEntries(entries, "", "files")[0]?.items).toHaveLength(PALETTE_FILE_LIMIT);
    expect(groupEntries(entries, "", "sessions").map((group) => group.section)).toEqual(["sessions", "tabs"]);
    expect(groupEntries(entries, "", "commands").map((group) => group.section)).toEqual(["commands"]);
    expect(groupEntries(entries, "", "all").map((group) => group.section)).toEqual(["commands", "sessions", "tabs"]);
    expect(groupEntries(entries, "file-1", "all").map((group) => group.section)).toEqual(["files"]);
  });

  it("remembers recent items in order, without duplicates and within the cap", () => {
    expect(rememberRecent(["a", "b"], "b")).toEqual(["b", "a"]);
    const ids = Array.from({ length: PALETTE_RECENT_LIMIT + 2 }, (_, index) => `id-${index}`);
    expect(rememberRecent(ids, "new")).toHaveLength(PALETTE_RECENT_LIMIT);
    expect(rememberRecent(ids, "new")[0]).toBe("new");
  });

  it("stores recent ids safely and retags the matching entries", () => {
    const values = new Map<string, string>();
    const storage = {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => {
        values.set(key, value);
      },
    };
    const entries = [...commandEntries(), entry("s1", "Session"), { ...entry("t1", "Tab"), section: "tabs" as const }];
    writeRecent(["s1", "command/new-session"], storage);
    expect(values.get(PALETTE_RECENT_KEY)).toBe('["s1","command/new-session"]');
    expect(readRecent(storage)).toEqual(["s1", "command/new-session"]);
    expect(withRecents(entries, ["s1", "command/new-session"]).map((item) => [item.id, item.section])).toEqual([
      ["s1", "recent"],
      ["command/new-session", "recent"],
      ["command/next-attention", "commands"],
      ["command/toggle-panel", "commands"],
      ["command/review", "commands"],
      ["command/archive", "commands"],
      ["command/notes", "commands"],
      ["command/toggle-usage", "commands"],
      ["command/harness-health", "commands"],
      ["command/cloud", "commands"],
      ["command/variants", "commands"],
      ["command/kraddies", "commands"],
      ["command/settings", "commands"],
      ["command/attention-inbox", "commands"],
      ["command/find-in-files", "commands"],
      ["command/toggle-activity", "commands"],
      ["command/split-pane", "commands"],
      ["command/new-chat", "commands"],
      ["command/text-larger", "commands"],
      ["command/text-smaller", "commands"],
      ["command/text-reset", "commands"],
      ["command/navigate-back", "commands"],
      ["command/navigate-forward", "commands"],
      ["t1", "tabs"],
    ]);
    expect(parseRecent("{oops")).toEqual([]);
    expect(parseRecent('["a",1,"b"]')).toEqual(["a", "b"]);
    expect(readRecent({ getItem: () => { throw new Error("blocked"); } })).toEqual([]);
  });

  it("concatenates commands, sessions and open tabs", () => {
    const state = stateOf([environment("main", [alpha], [session(1, "Palette work", 1, [alpha])], [group(1, "krad-ade")])]);
    const selected = { runtime: "local", environment: "main", session: 1 };
    expect(paletteEntries(state, selected).map((item) => item.section)).toEqual([
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "commands",
      "sessions",
      "tabs",
    ]);
    expect(paletteEntries(local, undefined).some((item) => item.section === "tabs")).toBe(false);
  });
});
