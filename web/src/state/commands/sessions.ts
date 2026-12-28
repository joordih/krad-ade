import type { AgentPreset } from "../../protocol/AgentPreset";
import type { AgentRef } from "../../protocol/AgentRef";
import type { ChatCommand } from "../../protocol/ChatCommand";
import type { ChatOpen } from "../../protocol/ChatOpen";
import type { Command } from "../../protocol/Command";
import type { EnvironmentName } from "../../protocol/EnvironmentName";
import type { GroupId } from "../../protocol/GroupId";
import type { NodeCommand } from "../../protocol/NodeCommand";
import type { Reply } from "../../protocol/Reply";
import type { Session } from "../../protocol/Session";
import type { SessionCommand } from "../../protocol/SessionCommand";
import type { SessionLook } from "../../protocol/SessionLook";
import type { TerminalId } from "../../protocol/TerminalId";
import type { TerminalNode } from "../../protocol/TerminalNode";
import { chatHarness, isChatHarness } from "../harnesses";
import { captureSessionChangesCommand } from "./changes";

export type SessionEditCommand = { area: "session" } & SessionCommand;
export type NodeEditCommand = { area: "node" } & NodeCommand;
export type ChatEditCommand = { area: "chat" } & ChatCommand;

export const NEW_SESSION_PREFIX = "Session";
export const NEW_CHAT_LABEL = "New chat";
const TITLE_SEPARATOR = " · ";
const DEFAULT_TEXT_SCALE = 1;
const FALLBACK_CHAT_HARNESS: AgentPreset = "ClaudeCode";

export function nextSessionId(sessions: readonly Pick<Session, "id">[] | undefined): number {
  return (sessions ?? []).reduce((last, session) => Math.max(last, session.id), 0) + 1;
}

export function nodeTitle(label: string, id: TerminalId): string {
  return `${label}${TITLE_SEPARATOR}${id}`;
}

export function newSessionCommand(
  environment: EnvironmentName,
  session: number,
  group: GroupId | null,
): SessionEditCommand {
  return { area: "session", environment, edit: { verb: "open", session, group, name: "", shown: true } };
}

export function newSessionCommands(
  environment: EnvironmentName,
  session: number,
  group: GroupId | null,
): [SessionEditCommand, Command] {
  return [newSessionCommand(environment, session, group), captureSessionChangesCommand(environment, session)];
}

export function selectSessionCommand(environment: EnvironmentName, session: number): SessionEditCommand {
  return { area: "session", environment, edit: { verb: "select", session } };
}

export function renameSessionCommand(
  environment: EnvironmentName,
  session: number,
  name: string,
): SessionEditCommand | undefined {
  const trimmed = name.trim();
  return trimmed
    ? { area: "session", environment, edit: { verb: "rename", session, name: trimmed } }
    : undefined;
}

export function toggleAttentionCommand(environment: EnvironmentName, session: number): SessionEditCommand {
  return { area: "session", environment, edit: { verb: "toggle_attention", session } };
}

export function setSessionLookCommand(
  environment: EnvironmentName,
  session: number,
  look: SessionLook,
): SessionEditCommand {
  return { area: "session", environment, edit: { verb: "set_look", session, look } };
}

export function renameNodeCommand(
  environment: EnvironmentName,
  terminal: TerminalId,
  title: string,
): NodeEditCommand | undefined {
  const trimmed = title.trim();
  return trimmed
    ? { area: "node", environment, edit: { verb: "set", terminal, field: { field: "title", value: trimmed } } }
    : undefined;
}

export type ClosingNode = Pick<TerminalNode, "id" | "kind">;

function stopNodeCommand(environment: EnvironmentName, { id, kind = "Terminal" }: ClosingNode): Command | undefined {
  const agent: AgentRef = { environment, terminal: id };
  if (kind === "Chat") return { area: "chat", verb: "close", chat: agent };
  if (kind === "Terminal") return { area: "terminal", verb: "close", terminal: agent };
  return undefined;
}

export function closeNodeCommands(environment: EnvironmentName, node: ClosingNode): Command[] {
  const stop = stopNodeCommand(environment, node);
  const close: NodeEditCommand = { area: "node", environment, edit: { verb: "close", terminal: node.id } };
  return stop ? [stop, close] : [close];
}

export function closesMissingTerminal(command: Command, reply: Reply): boolean {
  return (
    command.area === "terminal" && command.verb === "close" && reply.outcome === "refused" && reply.code === "not_found"
  );
}

export function closeSessionCommands(
  environment: EnvironmentName,
  session: number,
  nodes: readonly ClosingNode[],
): Command[] {
  return [
    ...nodes.flatMap((node) => closeNodeCommands(environment, node)),
    { area: "session", environment, edit: { verb: "close", session } },
  ];
}

export function chatNode(
  id: TerminalId,
  group: GroupId | null,
  harness: AgentPreset,
  title: string,
): TerminalNode {
  return {
    id,
    title,
    state: "Idle",
    harness,
    group,
    text_scale: DEFAULT_TEXT_SCALE,
    kind: "Chat",
  };
}

export function terminalNode(id: TerminalId, group: GroupId | null, title: string): TerminalNode {
  return { id, title, state: "Idle", group, text_scale: DEFAULT_TEXT_SCALE, kind: "Terminal" };
}

export function openNodeCommand(environment: EnvironmentName, node: TerminalNode): NodeEditCommand {
  return { area: "node", environment, edit: { verb: "open", node, place: { at: "tab", anchor: null } } };
}

export function openTerminalCommand(
  environment: EnvironmentName,
  terminal: TerminalId,
  preset: AgentPreset,
  cwd: string | null,
): Command {
  return {
    area: "terminal",
    verb: "open",
    terminal: { environment, terminal },
    intent: { intent: "preset", preset },
    cwd,
  };
}

export function openChatCommand(
  chat: AgentRef,
  node: TerminalNode | undefined,
  newResumeId: () => string,
  harness?: AgentPreset,
): ChatEditCommand {
  const resolved = node?.harness ? chatHarness(node.harness) : undefined;
  const chosen = harness ?? (resolved && isChatHarness(resolved) ? resolved : FALLBACK_CHAT_HARNESS);
  const choice = node?.choice;
  const effort = choice?.effort ?? null;
  const session: ChatOpen["session"] = node?.resume
    ? { kind: "resume", from: node.resume }
    : { kind: "start", from: newResumeId() };
  return {
    area: "chat",
    verb: "open",
    chat,
    start: {
      harness: chosen,
      model: choice?.model ?? null,
      effort,
      permission_mode: choice?.mode ?? null,
      mcp_servers: null,
      acp: { mode: choice?.agent_mode ?? null, options: [], effort },
      session,
      messages: [],
      notices: [],
    },
  };
}

export function newChatCommands(
  environment: EnvironmentName,
  id: TerminalId,
  group: GroupId | null,
  harness: AgentPreset,
  newResumeId: () => string,
): Command[] {
  const node = chatNode(id, group, harness, nodeTitle(NEW_CHAT_LABEL, id));
  return [openNodeCommand(environment, node), openChatCommand({ environment, terminal: id }, node, newResumeId, harness)];
}

export function newTerminalCommands(
  environment: EnvironmentName,
  id: TerminalId,
  group: GroupId | null,
  preset: AgentPreset,
  label: string,
  cwd: string | null,
): Command[] {
  const node = terminalNode(id, group, nodeTitle(label, id));
  return [openNodeCommand(environment, node), openTerminalCommand(environment, id, preset, cwd)];
}
