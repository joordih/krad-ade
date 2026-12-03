import { describe, expect, it } from "vitest";
import { placeUsageCommand, usagePlaceCommand, usageRefreshCommand } from "./usage";

describe("usage commands", () => {
  it("asks the runtime to refresh", () => {
    expect(usageRefreshCommand()).toEqual({ area: "usage", verb: "refresh" });
  });

  it("places usage for a spot or clears it", () => {
    const spot = { environment: "main", root: null };
    expect(usagePlaceCommand(spot)).toEqual({ area: "usage", verb: "place", spot });
    expect(usagePlaceCommand(null)).toEqual({ area: "usage", verb: "place", spot: null });
  });

  it("places the active environment only while the bar is shown", () => {
    expect(placeUsageCommand(true, "main")).toEqual({
      area: "usage",
      verb: "place",
      spot: { environment: "main", root: null },
    });
    expect(placeUsageCommand(false, "main")).toEqual({ area: "usage", verb: "place", spot: null });
    expect(placeUsageCommand(true, undefined)).toEqual({ area: "usage", verb: "place", spot: null });
  });
});
