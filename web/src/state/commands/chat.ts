import type { AgentPreset } from "../../protocol/AgentPreset";
import type { AgentRef } from "../../protocol/AgentRef";
import type { ChatCommand } from "../../protocol/ChatCommand";
import type { Command } from "../../protocol/Command";
import type { Mention } from "../../protocol/Mention";
import { openChatCommand } from "./sessions";

export type ChatAreaCommand = { area: "chat" } & ChatCommand;

const MENTION_LIMIT = 200;

export function promptCommand(chat: AgentRef, text: string, mentions: Mention[], working: boolean): ChatAreaCommand | undefined {
  const trimmed = text.trim();
  if (!trimmed && mentions.length === 0) return undefined;
  const prompt = { text: trimmed, mentions };
  return working ? { area: "chat", verb: "queue", chat, prompt } : { area: "chat", verb: "send", chat, prompt };
}

export function pickModelCommands(
  chat: AgentRef,
  current: AgentPreset,
  harness: AgentPreset,
  model: string,
  newResumeId: () => string,
): Command[] {
  if (harness === current) return [{ area: "chat", verb: "set_model", chat, model }];
  return [
    { area: "chat", verb: "close", chat },
    { area: "node", environment: chat.environment, edit: { verb: "set", terminal: chat.terminal, field: { field: "harness", value: harness } } },
    openChatCommand(chat, undefined, newResumeId, harness),
    { area: "chat", verb: "set_model", chat, model },
  ];
}

export function mentionsCommand(environment: string, root: string, query: string): ChatAreaCommand {
  return { area: "chat", verb: "mentions", environment, root, query, limit: MENTION_LIMIT };
}
