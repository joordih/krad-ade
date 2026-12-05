import { describe, expect, it } from "vitest";
import type { VaultEntry } from "../protocol/VaultEntry";
import {
  backlinks,
  buildVaultIndex,
  buildVaultTree,
  closeNoteTab,
  expandedTo,
  findNotes,
  hasTag,
  newEntryFolder,
  noteLinks,
  noteName,
  noteTags,
  noteTarget,
  noteTitle,
  openNoteTab,
  outline,
  outgoing,
  parentFolders,
  parseNote,
  pinNoteTab,
  resolveLink,
  titleFromStem,
  treeRows,
  vaultTags,
  wikiToMarkdown,
} from "./notes";

const texts = [
  { path: "Plan.md", text: "# Plan\n\nSee [[Architecture]] and [[Ideas]].\n" },
  { path: "Docs/Architecture.md", text: "---\naliases: [Arch]\ntags: [design]\n---\n# Architecture\n\n## Crates\n" },
  { path: "Ideas.md", text: "# Ideas\n\n[[Arch]] and [[Docs/Architecture#Crates]] #project/krad\n" },
  { path: "Archive/Ideas.md", text: "# Old ideas\n" },
];

const index = buildVaultIndex(texts);

function entry(path: string, kind: VaultEntry["kind"]): VaultEntry {
  return { path, kind };
}

describe("note syntax", () => {
  it("splits front matter from the body", () => {
    const parsed = parseNote("---\naliases: [Arch, Atlas]\ntags:\n  - design\n  - ui\n---\n# Title\n");
    expect(parsed.properties).toEqual({ aliases: "Arch, Atlas", tags: "design, ui" });
    expect(parsed.body).toBe("# Title\n");
    expect(parseNote("# No front matter").bodyLine).toBe(0);
  });

  it("derives titles from headings or file stems", () => {
    expect(noteTitle("# One\ntext\n")).toBe("One");
    expect(noteTitle("text only")).toBeUndefined();
    expect(titleFromStem("meeting-notes_2026")).toBe("Meeting notes 2026");
    expect(noteName("Ideas/Spark.md")).toBe("Spark");
  });

  it("parses wiki and markdown links outside code", () => {
    const body = "[[Target#Heading|Alias]] and ![[Embedded]] and [text](../Other.md#Part)\n`[[Code]]`\n```\n[[Fenced]]\n```\n";
    const links = noteLinks(body);
    expect(links.map((link) => [link.target, link.heading, link.alias, link.embed, link.syntax, link.line])).toEqual([
      ["Target", "Heading", "Alias", false, "wiki", 0],
      ["Embedded", undefined, undefined, true, "wiki", 0],
      ["../Other.md", "Part", undefined, false, "markdown", 0],
    ]);
  });

  it("outlines headings and skips code", () => {
    expect(outline("# One\ntext\n## Two ##\n####### seven\n#nospace\n```\n# no\n```\n")).toEqual([
      { level: 1, text: "One", line: 0 },
      { level: 2, text: "Two", line: 2 },
    ]);
  });

  it("finds tags but not heading markers or numbers", () => {
    expect(noteTags("# Title #heading-tag\n#project/krad and #rust, #2026 #rust\nissue#3\n")).toEqual([
      "heading-tag",
      "project/krad",
      "rust",
    ]);
  });

  it("turns wiki links into clickable markdown", () => {
    expect(wikiToMarkdown("See [[Docs/Plan#Next|the plan]] and ![[shot.png]].")).toBe(
      "See [the plan](krad-note:Docs%2FPlan%23Next) and ![shot.png](krad-note:shot.png).",
    );
  });
});

describe("vault index", () => {
  it("collects titles, aliases, tags and sorted paths", () => {
    expect(index.notes.map((note) => note.path)).toEqual([
      "Archive/Ideas.md",
      "Docs/Architecture.md",
      "Ideas.md",
      "Plan.md",
    ]);
    expect(index.byPath["Docs/Architecture.md"]?.aliases).toEqual(["Arch"]);
    expect(index.byPath["Docs/Architecture.md"]?.tags).toEqual(["design"]);
    expect(index.byPath["Ideas.md"]?.tags).toEqual(["project/krad"]);
    expect(index.byPath["Archive/Ideas.md"]?.title).toBe("Old ideas");
  });

  it("resolves wiki names, aliases and paths from the vault root", () => {
    expect(resolveLink(index, "Plan.md", noteLinks("[[Architecture]]")[0]!)).toBe("Docs/Architecture.md");
    expect(resolveLink(index, "Plan.md", noteLinks("[[Arch]]")[0]!)).toBe("Docs/Architecture.md");
    expect(resolveLink(index, "Plan.md", noteLinks("[[Docs/Architecture]]")[0]!)).toBe("Docs/Architecture.md");
    expect(resolveLink(index, "Plan.md", noteLinks("[[Missing]]")[0]!)).toBeUndefined();
    expect(resolveLink(index, "Plan.md", noteLinks("[[https://example.com]]")[0]!)).toBeUndefined();
  });

  it("resolves markdown links relative to the note folder", () => {    const nested = buildVaultIndex([
      { path: "Ideas/2026/Spark.md", text: "[plan](../Plan.md) [note](Note) [web](https://x.dev)\n" },
      { path: "Ideas/Plan.md", text: "# Plan\n" },
      { path: "Ideas/2026/Note.md", text: "# Note\n" },
    ]);
    const links = nested.byPath["Ideas/2026/Spark.md"]?.links ?? [];
    expect(links.map((link) => resolveLink(nested, "Ideas/2026/Spark.md", link))).toEqual([
      "Ideas/Plan.md",
      "Ideas/2026/Note.md",
      undefined,
    ]);
  });

  it("plans a note to open or create from a link", () => {
    expect(noteTarget(index, "Plan.md", "Arch", undefined, "wiki")).toEqual({
      path: "Docs/Architecture.md",
      headingLine: undefined,
    });
    expect(noteTarget(index, "Plan.md", "Ideas", "Missing", "wiki")).toEqual({
      path: "Ideas.md",
      headingLine: undefined,
    });
    expect(noteTarget(index, "Plan.md", "Brand new note", undefined, "wiki")).toEqual({ title: "Brand new note" });
    expect(noteTarget(index, "Plan.md", "https://example.com", undefined, "wiki")).toBeUndefined();
    expect(noteTarget(index, "Plan.md", "attachments/shot.png", undefined, "markdown")).toBeUndefined();
  });

  it("lists backlinks and outgoing links", () => {    expect(backlinks(index, "Docs/Architecture.md").map((link) => link.from)).toEqual([
      "Ideas.md",
      "Ideas.md",
      "Plan.md",
    ]);
    expect(backlinks(index, "Docs/Architecture.md").map((link) => link.line)).toEqual([2, 2, 2]);
    expect(outgoing(index, "Ideas.md").map((link) => [link.path, link.heading])).toEqual([
      ["Docs/Architecture.md", undefined],
      ["Docs/Architecture.md", "Crates"],
    ]);
  });

  it("counts tags, matches nested tags and searches titles", () => {
    expect(vaultTags(index)).toEqual([
      { tag: "design", count: 1 },
      { tag: "project/krad", count: 1 },
    ]);
    expect(hasTag(index, "Ideas.md", "project")).toBe(true);
    expect(hasTag(index, "Ideas.md", "project/krad")).toBe(true);
    expect(hasTag(index, "Ideas.md", "design")).toBe(false);
    expect(findNotes(index, "idea").map((note) => note.path)).toEqual(["Archive/Ideas.md", "Ideas.md"]);
    expect(findNotes(index, "arch").map((note) => note.path)).toEqual(["Docs/Architecture.md"]);
    expect(findNotes(index, "a", 1)).toHaveLength(1);
    expect(findNotes(index, "  ")).toEqual([]);
  });
});

describe("vault tree", () => {
  const entries = [
    entry("Docs", "folder"),
    entry("Docs/Architecture.md", "note"),
    entry("attachments", "folder"),
    entry("attachments/shot.png", "attachment"),
    entry("Ideas.md", "note"),
  ];
  const tree = buildVaultTree(entries);

  it("nests entries under their folders and sorts folders first", () => {
    expect(tree.map((node) => node.name)).toEqual(["attachments", "Docs", "Ideas.md"]);
    expect(tree[1]?.children.map((node) => node.path)).toEqual(["Docs/Architecture.md"]);
  });

  it("shows children only when their folder is expanded", () => {
    expect(treeRows(tree, new Set(), index, undefined).map((row) => row.node.path)).toEqual([
      "attachments",
      "Docs",
      "Ideas.md",
    ]);
    expect(treeRows(tree, new Set(["Docs"]), index, undefined).map((row) => row.node.path)).toEqual([
      "attachments",
      "Docs",
      "Docs/Architecture.md",
      "Ideas.md",
    ]);
  });

  it("filters attachments and untagged notes while keeping parent folders", () => {
    expect(treeRows(tree, new Set(), index, "design").map((row) => row.node.path)).toEqual(["Docs"]);
    expect(treeRows(tree, new Set(["Docs"]), index, "design").map((row) => row.node.path)).toEqual([
      "Docs",
      "Docs/Architecture.md",
    ]);
  });

  it("expands ancestors and picks the folder for a new entry", () => {
    expect(parentFolders("A/B/C.md")).toEqual(["A", "A/B"]);
    expect([...expandedTo(new Set(["X"]), "A/B/C.md")]).toEqual(["X", "A", "A/B"]);
    expect(newEntryFolder("A/B", "folder")).toBe("A/B");
    expect(newEntryFolder("A/B/C.md", "note")).toBe("A/B");
    expect(newEntryFolder(undefined, undefined)).toBe("");
  });
});

describe("note tabs", () => {
  it("opens, pins and closes tabs without duplicates", () => {
    const opened = openNoteTab([], "Plan.md");
    expect(opened).toEqual([{ path: "Plan.md", pinned: false }]);
    expect(openNoteTab(opened, "Plan.md")).toEqual(opened);
    expect(pinNoteTab(opened, "Plan.md")[0]?.pinned).toBe(true);
    expect(closeNoteTab(opened, "Plan.md")).toEqual([]);
  });
});
