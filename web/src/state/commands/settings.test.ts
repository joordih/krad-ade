import { describe, expect, it } from "vitest";
import type { Settings } from "../../protocol/Settings";
import { setSidebarDensityCommand } from "./settings";

const settings = (sidebar: Settings["sidebar"]): Settings => ({ sidebar }) as Settings;

describe("settings commands", () => {
  it("switches the sidebar density and keeps the rest of the layout", () => {
    const command = setSidebarDensityCommand(
      settings({ density: "normal", hidden: ["agent_counts"], hidden_views: ["Review"] }),
      "compact",
    );
    expect(command).toEqual({
      area: "settings",
      verb: "save",
      settings: {
        sidebar: { density: "compact", hidden: ["agent_counts"], hidden_views: ["Review"] },
      },
    });
  });

  it("adds a layout when the runtime has no sidebar settings yet", () => {
    expect(setSidebarDensityCommand(settings(undefined), "compact")).toMatchObject({
      settings: { sidebar: { density: "compact" } },
    });
  });
});
