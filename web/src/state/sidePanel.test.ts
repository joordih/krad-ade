import { describe, expect, it } from "vitest";
import {
  isSidePanelSection,
  SIDE_PANEL_SECTIONS,
  sidePanelRequest,
  type SidePanelSection,
} from "./sidePanel";

function request(section: unknown): Event {
  return { detail: { section } } as unknown as Event;
}

describe("side panel sections", () => {
  it("accepts the four known sections", () => {
    expect(SIDE_PANEL_SECTIONS).toEqual(["explorer", "changes", "search", "problems"]);
    for (const section of SIDE_PANEL_SECTIONS) expect(isSidePanelSection(section)).toBe(true);
  });

  it("rejects unknown sections", () => {
    expect(isSidePanelSection("terminal")).toBe(false);
    expect(isSidePanelSection(undefined)).toBe(false);
    expect(isSidePanelSection(1)).toBe(false);
  });

  it("reads a valid section from an open event", () => {
    expect(sidePanelRequest(request("search"))).toBe<SidePanelSection>("search");
    expect(sidePanelRequest(request("changes"))).toBe<SidePanelSection>("changes");
  });

  it("ignores malformed events", () => {
    expect(sidePanelRequest(request("terminal"))).toBeUndefined();
    expect(sidePanelRequest({} as Event)).toBeUndefined();
    expect(sidePanelRequest({ detail: null } as unknown as Event)).toBeUndefined();
    expect(sidePanelRequest({ detail: "search" } as unknown as Event)).toBeUndefined();
  });
});
