import { describe, expect, it } from "vitest";
import {
  arrangementStorage,
  closePane,
  fileIdOf,
  fileTabKey,
  focusPane,
  MAX_PANES,
  moveTabToPane,
  moveToOtherPane,
  nodeIdOf,
  nodeTabKey,
  paneById,
  panesKey,
  parseArrangement,
  readArrangement,
  reconcileArrangement,
  resizeSplit,
  reorderTab,
  showTab,
  singlePane,
  snapShare,
  splitPane,
  writeArrangement,
  type PaneStorage,
  type TabKey,
} from "./panes";

const NODE = nodeTabKey(1);
const NODE_TWO = nodeTabKey(2);
const NODE_THREE = nodeTabKey(3);
const FILE = fileTabKey("edit:/root/a.ts");

function fakeStorage(initial: Record<string, string> = {}): PaneStorage & { values: Record<string, string> } {
  const values = { ...initial };
  return {
    values,
    getItem: (key) => values[key] ?? null,
    setItem: (key, value) => {
      values[key] = value;
    },
    removeItem: (key) => {
      delete values[key];
    },
  };
}

describe("tab keys", () => {
  it("round-trips node tabs", () => {
    expect(nodeTabKey(12)).toBe("node:12");
    expect(nodeIdOf(nodeTabKey(12))).toBe(12);
    expect(fileIdOf(nodeTabKey(12))).toBeUndefined();
  });

  it("round-trips file tabs with separators in the id", () => {
    expect(fileIdOf(FILE)).toBe("edit:/root/a.ts");
    expect(nodeIdOf(FILE)).toBeUndefined();
  });

  it("rejects malformed keys", () => {
    expect(nodeIdOf("node:")).toBeUndefined();
    expect(nodeIdOf("nope")).toBeUndefined();
    expect(fileIdOf("file:")).toBeUndefined();
  });
});

describe("singlePane", () => {
  it("starts with one focused pane and the first tab active", () => {
    const arrangement = singlePane([NODE, NODE_TWO]);
    expect(arrangement.panes).toEqual([{ id: "pane-0", tabs: [NODE, NODE_TWO], active: NODE }]);
    expect(arrangement.root).toEqual({ kind: "pane", id: "pane-0" });
    expect(arrangement.focused).toBe("pane-0");
    expect(arrangement.next).toBe(1);
  });
});

describe("splitPane", () => {
  it("splits horizontally and moves the chosen tab into the new pane", () => {
    const arrangement = splitPane(singlePane([NODE, NODE_TWO]), "horizontal", NODE_TWO);
    expect(arrangement.panes).toHaveLength(2);
    expect(arrangement.root).toMatchObject({ kind: "split", axis: "horizontal", ratio: 0.5 });
    expect(paneById(arrangement, "pane-0")?.tabs).toEqual([NODE]);
    expect(paneById(arrangement, "pane-1")?.tabs).toEqual([NODE_TWO]);
    expect(arrangement.focused).toBe("pane-1");
    expect(arrangement.next).toBe(2);
    expect(arrangement.panes.map((pane) => pane.id)).toEqual(["pane-0", "pane-1"]);
  });

  it("splits vertically without a tab, leaving a focused empty pane", () => {
    const arrangement = splitPane(singlePane([NODE, NODE_TWO]), "vertical");
    expect(arrangement.root).toMatchObject({ kind: "split", axis: "vertical" });
    expect(paneById(arrangement, "pane-1")?.tabs).toEqual([]);
    expect(paneById(arrangement, "pane-1")?.active).toBeUndefined();
    expect(arrangement.focused).toBe("pane-1");
  });

  it("moves the only tab into the new pane, leaving the source empty", () => {
    const arrangement = splitPane(singlePane([NODE]), "horizontal", NODE);
    expect(paneById(arrangement, "pane-0")?.tabs).toEqual([]);
    expect(paneById(arrangement, "pane-0")?.active).toBeUndefined();
    expect(paneById(arrangement, "pane-1")?.tabs).toEqual([NODE]);
    expect(arrangement.focused).toBe("pane-1");
  });

  it("refuses unknown tabs and missing panes", () => {
    const arrangement = singlePane([NODE]);
    expect(splitPane(arrangement, "horizontal", nodeTabKey(9))).toBe(arrangement);
    const missing = { ...arrangement, focused: "pane-9" };
    expect(splitPane(missing, "horizontal")).toBe(missing);
  });

  it("stops at the desktop maximum of four panes", () => {
    let arrangement = singlePane([NODE, NODE_TWO, NODE_THREE, nodeTabKey(4), nodeTabKey(5)]);
    for (const key of [NODE_TWO, NODE_THREE, nodeTabKey(4), nodeTabKey(5)]) {
      arrangement = splitPane(arrangement, "horizontal", key);
    }
    expect(arrangement.panes).toHaveLength(MAX_PANES);
    expect(splitPane(arrangement, "horizontal")).toBe(arrangement);
  });
});

describe("closePane", () => {
  it("returns tabs to the first remaining pane and focuses it", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO]), "horizontal", NODE_TWO);
    const closed = closePane(split, "pane-1");
    expect(closed.panes).toHaveLength(1);
    expect(closed.panes[0]?.tabs).toEqual([NODE, NODE_TWO]);
    expect(closed.root).toEqual({ kind: "pane", id: "pane-0" });
    expect(closed.focused).toBe("pane-0");
  });

  it("leaves the last pane alone", () => {
    const arrangement = singlePane([NODE]);
    expect(closePane(arrangement, "pane-0")).toBe(arrangement);
    expect(closePane(arrangement, "pane-4")).toBe(arrangement);
  });
});

describe("reconcileArrangement", () => {
  it("returns the same arrangement when nothing changed", () => {
    const arrangement = singlePane([NODE, NODE_TWO]);
    expect(reconcileArrangement(arrangement, [NODE, NODE_TWO])).toBe(arrangement);
  });

  it("appends new tabs to the focused pane", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO]), "horizontal", NODE_TWO);
    const next = reconcileArrangement(split, [NODE, NODE_TWO, NODE_THREE]);
    expect(paneById(next, "pane-1")?.tabs).toEqual([NODE_TWO, NODE_THREE]);
    expect(paneById(next, "pane-0")?.tabs).toEqual([NODE]);
  });

  it("prunes closed tabs and collapses a pane that lost its last tab", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO]), "horizontal", NODE_TWO);
    const next = reconcileArrangement(split, [NODE]);
    expect(next.panes).toEqual([{ id: "pane-0", tabs: [NODE], active: NODE }]);
    expect(next.root).toEqual({ kind: "pane", id: "pane-0" });
    expect(next.focused).toBe("pane-0");
  });

  it("keeps a pane that was created empty", () => {
    const split = splitPane(singlePane([NODE]), "vertical");
    const next = reconcileArrangement(split, [NODE]);
    expect(next.panes).toHaveLength(2);
    expect(paneById(next, "pane-1")?.tabs).toEqual([]);
  });

  it("prunes file tabs that are no longer open", () => {
    const arrangement = singlePane([NODE, FILE]);
    const next = reconcileArrangement(arrangement, [NODE]);
    expect(next.panes[0]?.tabs).toEqual([NODE]);
    expect(next.panes[0]?.active).toBe(NODE);
  });

  it("falls back to the first remaining tab when the active one closes", () => {
    const arrangement = reconcileArrangement(singlePane([NODE, NODE_TWO]), [NODE, NODE_TWO, NODE_THREE]);
    const closed = reconcileArrangement(arrangement, [NODE_TWO, NODE_THREE]);
    expect(closed.panes[0]?.active).toBe(NODE_TWO);
  });

  it("deduplicates tabs held by more than one pane", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO]), "horizontal", NODE_TWO);
    const duplicated = {
      ...split,
      panes: split.panes.map((pane) => ({ ...pane, tabs: [NODE_TWO] })),
    };
    const next = reconcileArrangement(duplicated, [NODE, NODE_TWO]);
    expect(next.panes.flatMap((pane) => pane.tabs).filter((key) => key === NODE_TWO)).toHaveLength(1);
  });

  it("keeps a single empty pane when every tab closes", () => {
    const next = reconcileArrangement(singlePane([NODE]), []);
    expect(next.panes).toEqual([{ id: "pane-0", tabs: [], active: undefined }]);
  });
});

describe("moveTabToPane", () => {
  it("moves a tab to another pane at the end", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO, NODE_THREE]), "vertical", NODE_TWO);
    const next = moveTabToPane(split, NODE, "pane-1");
    expect(paneById(next, "pane-0")?.tabs).toEqual([NODE_THREE]);
    expect(paneById(next, "pane-1")?.tabs).toEqual([NODE_TWO, NODE]);
    expect(next.focused).toBe("pane-1");
    expect(paneById(next, "pane-1")?.active).toBe(NODE);
  });

  it("inserts at a clamped index", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO]), "vertical", NODE_TWO);
    const next = moveTabToPane(split, NODE, "pane-1", 0);
    expect(paneById(next, "pane-1")?.tabs).toEqual([NODE, NODE_TWO]);
    const end = moveTabToPane(next, NODE, "pane-1", 99);
    expect(paneById(end, "pane-1")?.tabs).toEqual([NODE_TWO, NODE]);
  });

  it("collapses a source pane emptied by the move", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO]), "vertical", NODE_TWO);
    const next = moveTabToPane(split, NODE_TWO, "pane-0");
    expect(next.panes).toHaveLength(1);
    expect(next.root).toEqual({ kind: "pane", id: "pane-0" });
    expect(next.panes[0]?.tabs).toEqual([NODE, NODE_TWO]);
  });

  it("reorders inside the same pane", () => {
    const arrangement = singlePane([NODE, NODE_TWO, NODE_THREE]);
    const next = moveTabToPane(arrangement, NODE, "pane-0", 2);
    expect(next.panes[0]?.tabs).toEqual([NODE_TWO, NODE_THREE, NODE]);
  });

  it("ignores unknown tabs and panes", () => {
    const arrangement = singlePane([NODE]);
    expect(moveTabToPane(arrangement, nodeTabKey(9), "pane-0")).toBe(arrangement);
    expect(moveTabToPane(arrangement, NODE, "pane-9")).toBe(arrangement);
  });
});

describe("reorderTab", () => {
  it("moves a tab forwards and backwards", () => {
    const arrangement = singlePane([NODE, NODE_TWO, NODE_THREE]);
    expect(reorderTab(arrangement, "pane-0", 0, 2).panes[0]?.tabs).toEqual([NODE_TWO, NODE_THREE, NODE]);
    expect(reorderTab(arrangement, "pane-0", 2, 0).panes[0]?.tabs).toEqual([NODE_THREE, NODE, NODE_TWO]);
  });

  it("clamps the target index and ignores invalid sources", () => {
    const arrangement = singlePane([NODE, NODE_TWO]);
    expect(reorderTab(arrangement, "pane-0", 0, 99).panes[0]?.tabs).toEqual([NODE_TWO, NODE]);
    expect(reorderTab(arrangement, "pane-0", 3, 0)).toBe(arrangement);
    expect(reorderTab(arrangement, "pane-0", -1, 0)).toBe(arrangement);
    expect(reorderTab(arrangement, "pane-2", 0, 1)).toBe(arrangement);
  });

  it("returns the same arrangement when the index does not change", () => {
    const arrangement = singlePane([NODE, NODE_TWO]);
    expect(reorderTab(arrangement, "pane-0", 0, 0)).toBe(arrangement);
  });
});

describe("moveToOtherPane", () => {
  it("moves into the first pane that is not the source", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO, NODE_THREE]), "horizontal", NODE_TWO);
    const next = moveToOtherPane(split, NODE_TWO);
    expect(paneById(next, "pane-0")?.tabs).toEqual([NODE, NODE_THREE, NODE_TWO]);
  });

  it("does nothing in a single pane", () => {
    const arrangement = singlePane([NODE]);
    expect(moveToOtherPane(arrangement, NODE)).toBe(arrangement);
  });
});

describe("showTab and focusPane", () => {
  it("activates the tab in its pane and focuses that pane", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO, NODE_THREE]), "horizontal", NODE_TWO);
    const next = showTab(split, NODE);
    expect(next.focused).toBe("pane-0");
    expect(paneById(next, "pane-0")?.active).toBe(NODE);
  });

  it("focuses a known pane only", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO]), "horizontal", NODE_TWO);
    expect(focusPane(split, "pane-0").focused).toBe("pane-0");
    expect(focusPane(split, "pane-0")).not.toBe(split);
    expect(focusPane(split, "pane-9")).toBe(split);
  });
});

describe("resizeSplit", () => {
  it("clamps to the minimum pane share", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO]), "horizontal", NODE_TWO);
    const next = resizeSplit(split, "split-1", 0.01);
    expect(next.root).toMatchObject({ kind: "split", ratio: 0.15 });
    expect(resizeSplit(split, "split-1", 0.99).root).toMatchObject({ ratio: 0.85 });
  });

  it("snaps close ratios to the desktop stops", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO]), "horizontal", NODE_TWO);
    expect(snapShare(0.49)).toBe(0.5);
    expect(snapShare(0.66)).toBe(2 / 3);
    expect(snapShare(0.4)).toBe(0.4);
    expect(resizeSplit(split, "split-1", 0.51).root).toMatchObject({ ratio: 0.5 });
  });

  it("ignores unknown dividers and bad ratios", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO]), "horizontal", NODE_TWO);
    expect(resizeSplit(split, "split-9", 0.4)).toBe(split);
    expect(resizeSplit(split, "split-1", Number.NaN)).toBe(split);
  });

  it("returns the same arrangement for an unchanged ratio", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO]), "horizontal", NODE_TWO);
    expect(resizeSplit(split, "split-1", 0.5)).toBe(split);
  });
});

describe("persistence", () => {
  it("keys arrangements per runtime environment and session", () => {
    expect(panesKey("local", "repo", 1)).not.toBe(panesKey("local", "repo", 2));
    expect(panesKey("local", "repo", 1)).not.toBe(panesKey("runner", "repo", 1));
    expect(panesKey("local", "repo", 1)).toContain("krad-web-panes:");
  });

  it("round-trips an arrangement through storage", () => {
    const storage = fakeStorage();
    const split = resizeSplit(splitPane(singlePane([NODE, FILE]), "vertical", FILE), "split-1", 0.4);
    writeArrangement(storage, "key", split);
    expect(readArrangement(storage, "key")).toEqual(split);
  });

  it("reads nothing for missing or corrupt values", () => {
    const storage = fakeStorage({ bad: "{", empty: "" });
    expect(readArrangement(storage, "missing")).toBeUndefined();
    expect(readArrangement(storage, "bad")).toBeUndefined();
    expect(readArrangement(storage, "empty")).toBeUndefined();
    expect(readArrangement(undefined, "key")).toBeUndefined();
    expect(parseArrangement(null)).toBeUndefined();
  });

  it("survives storage that throws", () => {
    const throwing: PaneStorage = {
      getItem: () => {
        throw new Error("blocked");
      },
      setItem: () => {
        throw new Error("blocked");
      },
      removeItem: () => {
        throw new Error("blocked");
      },
    };
    expect(readArrangement(throwing, "key")).toBeUndefined();
    expect(() => writeArrangement(throwing, "key", singlePane([NODE]))).not.toThrow();
    expect(readArrangement(arrangementStorage(), "krad-web-panes:test-missing")).toBeUndefined();
  });

  it("rejects arrangements with a broken tree or duplicates", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO]), "horizontal", NODE_TWO);
    const text = (value: unknown) => JSON.stringify(value);
    expect(parseArrangement(text({ ...split, panes: [] }))).toBeUndefined();
    expect(parseArrangement(text({ ...split, focused: "pane-9" }))).toBeUndefined();
    expect(parseArrangement(text({ ...split, next: 0 }))).toBeUndefined();
    expect(parseArrangement(text({ ...split, root: { kind: "pane", id: "pane-0" } }))).toBeUndefined();
    expect(
      parseArrangement(
        text({
          ...split,
          panes: split.panes.map((pane) => ({ ...pane, tabs: [NODE] })),
        }),
      ),
    ).toBeUndefined();
    expect(parseArrangement(text({ ...split, panes: [split.panes[0], split.panes[0]] }))).toBeUndefined();
  });

  it("rejects ids that the next counter would reuse", () => {
    const split = splitPane(singlePane([NODE, NODE_TWO]), "horizontal", NODE_TWO);
    const text = (value: unknown) => JSON.stringify(value);
    expect(parseArrangement(text({ ...split, next: 1 }))).toBeUndefined();
    expect(
      parseArrangement(text({ ...split, root: { ...split.root, id: "split-7" }, next: 7 })),
    ).toBeUndefined();
  });

  it("rejects duplicate split ids", () => {
    const nested = splitPane(splitPane(singlePane([NODE, NODE_TWO]), "horizontal", NODE_TWO), "vertical");
    const copy = JSON.parse(JSON.stringify(nested)) as { root: { id?: string } };
    copy.root.id = "split-2";
    expect(parseArrangement(JSON.stringify(copy))).toBeUndefined();
  });

  it("accepts a tab key for a tab the runtime has not reported yet", () => {
    const arrangement = singlePane([NODE as TabKey]);
    expect(parseArrangement(JSON.stringify(arrangement))).toEqual(arrangement);
  });
});
