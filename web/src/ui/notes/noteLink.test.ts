import { describe, expect, it } from "vitest";
import { noteUrlTransform, WIKI_PREFIX } from "./noteLink";

describe("noteUrlTransform", () => {
  it("keeps wiki note links that the markdown renderer would drop", () => {
    const href = `${WIKI_PREFIX}${encodeURIComponent("second-note")}`;
    expect(noteUrlTransform(href)).toBe(href);
  });

  it("keeps links the markdown renderer already allows", () => {
    expect(noteUrlTransform("https://example.com/notes")).toBe("https://example.com/notes");
    expect(noteUrlTransform("mailto:notes@example.com")).toBe("mailto:notes@example.com");
  });

  it("drops scripts and unknown schemes", () => {
    expect(noteUrlTransform("javascript:alert(1)")).toBe("");
    expect(noteUrlTransform("data:text/html,hi")).toBe("");
  });
});
