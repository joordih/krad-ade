import type { AttentionCommand } from "../../protocol/AttentionCommand";
import type { AttentionTarget } from "../../protocol/AttentionTarget";
import type { Command } from "../../protocol/Command";

export type AttentionEditCommand = { area: "attention" } & AttentionCommand;

export function seenAttentionCommand(target: AttentionTarget): AttentionEditCommand {
  return { area: "attention", verb: "seen", target };
}

export function dismissAttentionCommand(target: AttentionTarget): AttentionEditCommand {
  return { area: "attention", verb: "dismiss", target };
}

export function clearAttentionHistoryCommand(): Command {
  return { area: "attention", verb: "clear_history" };
}
