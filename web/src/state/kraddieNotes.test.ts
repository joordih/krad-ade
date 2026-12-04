import { describe, expect, it } from "vitest";
import { MAX_USE_NOTES, useNoteTitles } from "./kraddieNotes";

describe("kraddie use notes", () => {
  it("keeps titled notes once and ignores blank lines", () => {
    expect(useNoteTitles("Alpha\n\n Beta \nalpha\nBeta")).toEqual(["Alpha", "Beta", "alpha"]);
  });

  it("tells at most twelve notes", () => {
    const text = Array.from({ length: MAX_USE_NOTES + 3 }, (_, at) => `Note ${at}`).join("\n");
    expect(useNoteTitles(text)).toHaveLength(MAX_USE_NOTES);
  });
});
