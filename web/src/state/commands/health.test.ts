import { describe, expect, it } from "vitest";
import { checkHarnessHealthCommand, healthCheckCommand } from "./health";

describe("health commands", () => {
  it("checks a spot, defaulting to the whole app", () => {
    expect(healthCheckCommand()).toEqual({ area: "health", verb: "check", spot: {} });
    expect(healthCheckCommand({ environment: "main", root: "/repo" })).toEqual({
      area: "health",
      verb: "check",
      spot: { environment: "main", root: "/repo" },
    });
  });

  it("checks the active environment with its group root", () => {
    expect(checkHarnessHealthCommand("main", "/repo")).toEqual({
      area: "health",
      verb: "check",
      spot: { environment: "main", root: "/repo" },
    });
    expect(checkHarnessHealthCommand(undefined, undefined)).toEqual({
      area: "health",
      verb: "check",
      spot: { environment: null, root: null },
    });
  });
});
