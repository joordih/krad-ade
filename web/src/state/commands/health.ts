import type { Command } from "../../protocol/Command";
import type { HarnessSpot } from "../../protocol/HarnessSpot";
import type { HealthCommand } from "../../protocol/HealthCommand";

export type HealthEditCommand = { area: "health" } & HealthCommand;

export function healthCheckCommand(spot: HarnessSpot = {}): HealthEditCommand {
  return { area: "health", verb: "check", spot };
}

export function checkHarnessHealthCommand(environment: string | undefined, root: string | undefined): Command {
  return healthCheckCommand({ environment: environment ?? null, root: root ?? null });
}
