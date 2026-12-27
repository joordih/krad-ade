import { describe, expect, it } from "vitest";
import { fencedCode, grammarOf, opensOutside, sourceOf } from "./markdownSource";

describe("answer markdown", () => {
  it("reads the language and the code of a fence without its last line break", () => {
    const code = { type: "element", properties: { className: ["language-rust"] }, children: [{ type: "text", value: "fn main() {}\n" }] };
    expect(fencedCode({ type: "element", children: [code] })).toEqual({ language: "rust", code: "fn main() {}" });
    expect(fencedCode({ type: "element", children: [{ ...code, properties: {} }] }).language).toBe("text");
    expect(fencedCode(undefined)).toEqual({ language: "text", code: "" });
  });

  it("copies a table as the Markdown it was written in", () => {
    const text = "Before\n\n| a |\n|---|\n| 1 |";
    const node = { type: "element", position: { start: { offset: 8 }, end: { offset: text.length } } };
    expect(sourceOf(node, text)).toBe("| a |\n|---|\n| 1 |");
    expect(sourceOf({ type: "element" }, text)).toBe("");
  });

  it("finds a grammar by its name or a file suffix", () => {
    expect(grammarOf("rust")).toBe("rust");
    expect(grammarOf("rs")).toBe("rust");
    expect(grammarOf("no-such-language")).toBeUndefined();
  });

  it("opens only web links in a tab of their own", () => {
    expect(opensOutside("https://example.test/a")).toBe(true);
    expect(opensOutside("src/main.rs")).toBe(false);
    expect(opensOutside(undefined)).toBe(false);
  });
});
