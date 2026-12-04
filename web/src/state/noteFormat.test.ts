import { describe, expect, it } from "vitest";
import { applyFormat, attachmentLink, attachmentParts, insertSnippet } from "./noteFormat";

describe("note formatting", () => {
  it("wraps the selection and keeps it selected", () => {
    expect(applyFormat("hello world", 6, 11, "bold")).toEqual({ text: "hello **world**", start: 8, end: 13 });
    expect(applyFormat("hello", 0, 5, "code")).toEqual({ text: "`hello`", start: 1, end: 6 });
    expect(applyFormat("", 0, 0, "italic")).toEqual({ text: "*text*", start: 1, end: 5 });
  });

  it("prefixes every selected line", () => {
    expect(applyFormat("one\ntwo", 0, 7, "bullet")).toEqual({ text: "- one\n- two", start: 0, end: 11 });
    expect(applyFormat("one\ntwo", 4, 7, "quote")).toEqual({ text: "one\n> two", start: 4, end: 9 });
    expect(applyFormat("one", 0, 3, "task")).toEqual({ text: "- [ ] one", start: 0, end: 9 });
  });

  it("wraps blocks and inserts rules", () => {
    expect(applyFormat("x", 0, 1, "code_block")).toEqual({ text: "```\nx\n```", start: 4, end: 5 });
    expect(applyFormat("x", 1, 1, "divider")).toEqual({ text: "x\n---\n", start: 6, end: 6 });
  });

  it("builds links and selects the placeholder url", () => {
    expect(applyFormat("hello", 0, 5, "link")).toEqual({ text: "[hello](url)", start: 8, end: 11 });
  });

  it("inserts snippets at the cursor", () => {
    expect(insertSnippet("abc", 1, 1, "X")).toEqual({ text: "aXbc", start: 2, end: 2 });
    expect(insertSnippet("abc", 1, 2, "X")).toEqual({ text: "aXc", start: 2, end: 2 });
    expect(insertSnippet("abc", 9, 9, "X")).toEqual({ text: "abcX", start: 4, end: 4 });
  });
});

describe("attachments", () => {
  it("links attachments relative to the note folder with escaped spaces", () => {
    expect(attachmentLink("Plan.md", "attachments/Pasted image 2.png")).toBe(
      "![](attachments/Pasted%20image%202.png)",
    );
    expect(attachmentLink("Ideas/2026/Spark.md", "attachments/a.png")).toBe("![](../../attachments/a.png)");
  });

  it("splits an attachment name into stem and extension", () => {
    expect(attachmentParts("Pasted image 2.png")).toEqual({ stem: "Pasted image 2", extension: "png" });
    expect(attachmentParts("notes")).toEqual({ stem: "notes", extension: "" });
    expect(attachmentParts("folder/photo.jpeg")).toEqual({ stem: "photo", extension: "jpeg" });
    expect(attachmentParts("")).toBeUndefined();
  });
});
