import { describe, expect, it } from "vitest";
import type { TerminalNode } from "../protocol/TerminalNode";
import {
  closeFileTab,
  fileTabId,
  fileTabsKey,
  hideFileTabs,
  NO_FILE_TABS,
  openFileTab,
  parseFileTabs,
  pinFileTab,
  runtimeFileNode,
  showFileTab,
  shownFileTab,
} from "./fileTabs";

const edit = "edit" as const;
const changes = "changes" as const;

function id(path: string, view: "edit" | "changes" = "edit"): string {
  return fileTabId({ path, view });
}

describe("file tabs", () => {
  it("opens a file as a shown preview tab", () => {
    expect(openFileTab(NO_FILE_TABS, "/r/a.ts", edit, "preview")).toEqual({
      tabs: [{ path: "/r/a.ts", pinned: false, view: "edit" }],
      shown: id("/r/a.ts"),
    });
  });

  it("replaces the preview tab in place with the next previewed file", () => {
    const pinned = openFileTab(NO_FILE_TABS, "/r/p.ts", edit, "pinned");
    const previewed = openFileTab(pinned, "/r/a.ts", edit, "preview");
    const replaced = openFileTab(previewed, "/r/b.ts", edit, "preview");
    expect(replaced.tabs).toEqual([
      { path: "/r/p.ts", pinned: true, view: "edit" },
      { path: "/r/b.ts", pinned: false, view: "edit" },
    ]);
    expect(replaced.shown).toBe(id("/r/b.ts"));
  });

  it("adds a pinned tab beside the preview one", () => {
    const state = openFileTab(openFileTab(NO_FILE_TABS, "/r/a.ts", edit, "preview"), "/r/b.ts", edit, "pinned");
    expect(state.tabs).toEqual([
      { path: "/r/a.ts", pinned: false, view: "edit" },
      { path: "/r/b.ts", pinned: true, view: "edit" },
    ]);
  });

  it("pins a preview tab by double click or by opening it pinned", () => {
    const previewed = openFileTab(NO_FILE_TABS, "/r/a.ts", edit, "preview");
    expect(pinFileTab(previewed, id("/r/a.ts")).tabs).toEqual([{ path: "/r/a.ts", pinned: true, view: "edit" }]);
    expect(openFileTab(previewed, "/r/a.ts", edit, "pinned").tabs).toEqual([{ path: "/r/a.ts", pinned: true, view: "edit" }]);
    const kept = openFileTab(pinFileTab(previewed, id("/r/a.ts")), "/r/b.ts", edit, "preview");
    expect(kept.tabs).toHaveLength(2);
  });

  it("keeps the code and the diff of one file in separate tabs", () => {
    const code = openFileTab(NO_FILE_TABS, "/r/a.ts", edit, "pinned");
    const diff = openFileTab(code, "/r/a.ts", changes, "preview");
    expect(diff.tabs).toHaveLength(2);
    expect(diff.tabs.map(fileTabId)).toEqual([id("/r/a.ts"), id("/r/a.ts", "changes")]);
    expect(diff.shown).toBe(id("/r/a.ts", "changes"));
    expect(shownFileTab(diff)?.view).toBe("changes");
  });

  it("focuses a file that is already open instead of opening it twice", () => {
    const state = openFileTab(openFileTab(NO_FILE_TABS, "/r/a.ts", edit, "pinned"), "/r/b.ts", edit, "pinned");
    const focused = openFileTab(hideFileTabs(state), "/r/a.ts", edit, "preview");
    expect(focused.tabs).toEqual(state.tabs);
    expect(focused.shown).toBe(id("/r/a.ts"));
    expect(focused.tabs[0]?.pinned).toBe(true);
  });

  it("shows the neighbour when the shown tab closes and the chat after the last one", () => {
    const state = openFileTab(openFileTab(openFileTab(NO_FILE_TABS, "/r/a", edit, "pinned"), "/r/b", edit, "pinned"), "/r/c", edit, "pinned");
    const middle = closeFileTab(showFileTab(state, id("/r/b")), id("/r/b"));
    expect(middle.tabs.map((tab) => tab.path)).toEqual(["/r/a", "/r/c"]);
    expect(middle.shown).toBe(id("/r/c"));
    expect(closeFileTab(state, id("/r/a")).shown).toBe(id("/r/c"));
    expect(closeFileTab(openFileTab(NO_FILE_TABS, "/r/a", edit, "preview"), id("/r/a"))).toEqual(NO_FILE_TABS);
    expect(closeFileTab(hideFileTabs(state), id("/r/c")).shown).toBeUndefined();
  });

  it("finds a file the runtime already has open as a tab", () => {
    const node = { id: 4, file: { path: "/r/a.ts", pinned: true } } as TerminalNode;
    const changed = { id: 5, file: { path: "/r/b.ts", pinned: true, view: "changes" } } as TerminalNode;
    expect(runtimeFileNode([node, changed], "/r/a.ts")).toBe(node);
    expect(runtimeFileNode([node, changed], "/r/b.ts")).toBeUndefined();
  });

  it("reads back what it kept and ignores anything else", () => {
    const state = openFileTab(NO_FILE_TABS, "/r/a.ts", { commit: "abc123" }, "pinned");
    expect(parseFileTabs(JSON.stringify(state))).toEqual(state);
    expect(parseFileTabs(JSON.stringify({ tabs: [{ path: 1 }], shown: "/x" }))).toEqual(NO_FILE_TABS);
    expect(parseFileTabs("{")).toEqual(NO_FILE_TABS);
    expect(parseFileTabs(null)).toEqual(NO_FILE_TABS);
    expect(fileTabsKey("local", "Work", 3)).not.toBe(fileTabsKey("local", "Work", 4));
  });

  it("updates tabs kept before views existed", () => {
    const legacy = JSON.stringify({ tabs: [{ path: "/r/a.ts", pinned: false }], shown: "/r/a.ts" });
    expect(parseFileTabs(legacy)).toEqual({
      tabs: [{ path: "/r/a.ts", pinned: false, view: "edit" }],
      shown: id("/r/a.ts"),
    });
  });
});
