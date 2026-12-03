import type { GroupId } from "../../protocol/GroupId";
import type { VariantCommand } from "../../protocol/VariantCommand";
import type { VariantId } from "../../protocol/VariantId";
import type { VariantRemoval } from "../../protocol/VariantRemoval";
import type { VariantRunId } from "../../protocol/VariantRunId";
import type { VariantsOrder } from "../../protocol/VariantsOrder";
import type { WinnerOutcome } from "../../protocol/WinnerOutcome";

export type VariantAreaCommand = { area: "variant" } & VariantCommand;

const FORCED_REMOVAL: VariantRemoval = "forced";

export function runVariantsCommand(environment: string, group: GroupId, order: VariantsOrder): VariantAreaCommand {
  return { area: "variant", environment, act: { verb: "run", group, order } };
}

export function pickVariantCommand(
  environment: string,
  run: VariantRunId,
  winner: VariantId,
  outcome: WinnerOutcome,
  removal: VariantRemoval = FORCED_REMOVAL,
): VariantAreaCommand {
  return { area: "variant", environment, act: { verb: "pick", run, winner, outcome, removal } };
}

export function retestVariantCommand(environment: string, run: VariantRunId, variant: VariantId): VariantAreaCommand {
  return { area: "variant", environment, act: { verb: "retest", run, variant } };
}

export function checkVariantWorktreesCommand(environment: string): VariantAreaCommand {
  return { area: "variant", environment, act: { verb: "check_worktrees" } };
}
