import { describe, expect, it } from "vitest";
import { movablePaths, toggleChecked } from "./noteMove";

describe("note moves", () => {
  it("moves only entries that would change folder and never into themselves", () => {
    expect(movablePaths(["a.md", "folder/b.md", "folder", "a.md"], "folder")).toEqual(["a.md"]);
    expect(movablePaths(["folder", "folder/b.md"], "folder")).toEqual([]);
    expect(movablePaths(["folder/b.md"], "other")).toEqual(["folder/b.md"]);
  });

  it("toggles one path in a multi-selection", () => {
    const first = toggleChecked(new Set(["a.md"]), "b.md");
    expect([...first]).toEqual(["a.md", "b.md"]);
    expect([...toggleChecked(first, "a.md")]).toEqual(["b.md"]);
  });
});
