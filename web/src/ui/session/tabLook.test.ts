import { describe, expect, it } from "vitest";
import { stateDot, tabGlyph } from "./tabLook";

describe("a tab's look", () => {
  it("draws the kind of the tab like the desktop", () => {
    expect(tabGlyph("Chat")).toBe("chat");
    expect(tabGlyph("Terminal")).toBe("shell");
    expect(tabGlyph("File")).toBe("file");
  });

  it("dots waiting and finished tabs only", () => {
    expect(stateDot("WaitingForInput")).toBe("waiting");
    expect(stateDot("Done")).toBe("unread");
    expect(stateDot("Working")).toBeUndefined();
    expect(stateDot("Idle")).toBeUndefined();
  });
});
