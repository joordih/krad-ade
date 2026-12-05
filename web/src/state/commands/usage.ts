import type { Command } from "../../protocol/Command";
import type { HarnessSpot } from "../../protocol/HarnessSpot";
import type { UsageCommand } from "../../protocol/UsageCommand";

export type UsageEditCommand = { area: "usage" } & UsageCommand;

export function usageRefreshCommand(): UsageEditCommand {
  return { area: "usage", verb: "refresh" };
}

export function usagePlaceCommand(spot: HarnessSpot | null): UsageEditCommand {
  return { area: "usage", verb: "place", spot };
}

export function placeUsageCommand(shown: boolean, environment: string | undefined): Command {
  return usagePlaceCommand(shown && environment ? { environment, root: null } : null);
}
