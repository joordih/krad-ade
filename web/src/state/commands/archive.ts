import type { EnvironmentName } from "../../protocol/EnvironmentName";
import type { NodeCommand } from "../../protocol/NodeCommand";
import type { SessionCommand } from "../../protocol/SessionCommand";
import type { TerminalId } from "../../protocol/TerminalId";

export type SessionEditCommand = { area: "session" } & SessionCommand;
export type NodeEditCommand = { area: "node" } & NodeCommand;

export function reopenArchivedSessionCommand(
  environment: EnvironmentName,
  archived: number,
): SessionEditCommand {
  return { area: "session", environment, edit: { verb: "reopen", archived } };
}

export function deleteArchivedSessionCommand(
  environment: EnvironmentName,
  archived: number,
): SessionEditCommand {
  return { area: "session", environment, edit: { verb: "delete_archived", archived } };
}

export function reopenArchivedChatCommand(
  environment: EnvironmentName,
  terminal: TerminalId,
): NodeEditCommand {
  return { area: "node", environment, edit: { verb: "reopen_archived_chat", terminal } };
}

export function deleteArchivedChatCommand(
  environment: EnvironmentName,
  terminal: TerminalId,
): NodeEditCommand {
  return { area: "node", environment, edit: { verb: "delete_archived_chat", terminal } };
}
