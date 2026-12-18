import type { AgentPreset } from "../../protocol/AgentPreset";
import type { AgentRef } from "../../protocol/AgentRef";
import type { AcpAuthMethodId } from "../../protocol/AcpAuthMethodId";
import type { AcpConfigOptionId } from "../../protocol/AcpConfigOptionId";
import type { AcpConfigValue } from "../../protocol/AcpConfigValue";
import type { AcpModeId } from "../../protocol/AcpModeId";
import type { AskAnswer } from "../../protocol/AskAnswer";
import type { ChatCommand } from "../../protocol/ChatCommand";
import type { ChatImage } from "../../protocol/ChatImage";
import type { Command } from "../../protocol/Command";
import type { Effort } from "../../protocol/Effort";
import type { HistoryAsk } from "../../protocol/HistoryAsk";
import type { Mention } from "../../protocol/Mention";
import type { PastedImage } from "../../protocol/PastedImage";
import type { Prompt } from "../../protocol/Prompt";
import type { PermissionMode } from "../../protocol/PermissionMode";
import type { PickedAnswer } from "../../protocol/PickedAnswer";
import type { RewindScope } from "../../protocol/RewindScope";
import { openChatCommand } from "./sessions";

export type ChatAreaCommand = { area: "chat" } & ChatCommand;

const MENTION_LIMIT = 200;

export function promptCommand(chat: AgentRef, text: string, mentions: Mention[], working: boolean): ChatAreaCommand | undefined {
  const trimmed = text.trim();
  if (!trimmed && mentions.length === 0) return undefined;
  const prompt = { text: trimmed, mentions };
  return working ? { area: "chat", verb: "queue", chat, prompt } : { area: "chat", verb: "send", chat, prompt };
}

export function unqueueCommand(chat: AgentRef, index: number): ChatAreaCommand {
  return { area: "chat", verb: "unqueue", chat, index };
}

export function sendNowCommand(chat: AgentRef, index: number): ChatAreaCommand {
  return { area: "chat", verb: "send_now", chat, index };
}

export function interruptCommand(chat: AgentRef): ChatAreaCommand {
  return { area: "chat", verb: "interrupt", chat };
}

export function cancelQuotaWaitCommand(chat: AgentRef): ChatAreaCommand {
  return { area: "chat", verb: "cancel_quota_wait", chat };
}

export function setModelCommand(chat: AgentRef, model: string): ChatAreaCommand {
  return { area: "chat", verb: "set_model", chat, model };
}

export function closeChatCommand(chat: AgentRef): ChatAreaCommand {
  return { area: "chat", verb: "close", chat };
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

export function setEffortCommand(chat: AgentRef, effort: Effort): ChatAreaCommand {
  return { area: "chat", verb: "set_effort", chat, effort };
}

export function setThinkingCommand(chat: AgentRef, thinking: boolean): ChatAreaCommand {
  return { area: "chat", verb: "set_thinking", chat, thinking };
}

export function rewindCommand(chat: AgentRef, index: number, prompt: Prompt, scope: RewindScope): ChatAreaCommand {
  return { area: "chat", verb: "rewind", chat, index, prompt, scope };
}

export function historyCommand(environment: string, ask: HistoryAsk): ChatAreaCommand {
  return { area: "chat", verb: "history", environment, ask };
}

export function setPermissionModeCommand(chat: AgentRef, mode: PermissionMode): ChatAreaCommand {
  return { area: "chat", verb: "set_permission_mode", chat, mode };
}

export function setAcpModeCommand(chat: AgentRef, mode: AcpModeId): ChatAreaCommand {
  return { area: "chat", verb: "set_acp_mode", chat, mode };
}

export function setAcpOptionCommand(chat: AgentRef, option: AcpConfigOptionId, value: AcpConfigValue): ChatAreaCommand {
  return { area: "chat", verb: "set_acp_option", chat, option, value };
}

export function signInAcpCommand(chat: AgentRef, method: AcpAuthMethodId): ChatAreaCommand {
  return { area: "chat", verb: "sign_in", chat, method };
}

export function attachImageCommand(chat: AgentRef, image: PastedImage): ChatAreaCommand {
  return { area: "chat", verb: "attach_image", chat, image };
}

export function forgetImagesCommand(chat: AgentRef): ChatAreaCommand {
  return { area: "chat", verb: "forget_images", chat };
}

export function readImageCommand(image: ChatImage): ChatAreaCommand {
  return { area: "chat", verb: "read_image", image };
}

export function pageCommand(chat: AgentRef, before: number, count: number): ChatAreaCommand {
  return { area: "chat", verb: "page", chat, before, count };
}

export function answerAskCommand(chat: AgentRef, ask: number, answer: AskAnswer): ChatAreaCommand {
  return { area: "chat", verb: "answer_ask", chat, ask, answer };
}

export function answerQuestionCommand(chat: AgentRef, ask: number, answers: PickedAnswer[]): ChatAreaCommand {
  return { area: "chat", verb: "answer_question", chat, ask, answers };
}

export function approvePlanCommand(chat: AgentRef, ask: number, mode: PermissionMode): ChatAreaCommand {
  return { area: "chat", verb: "approve_plan", chat, ask, mode };
}

export function mentionsCommand(environment: string, root: string, query: string): ChatAreaCommand {
  return { area: "chat", verb: "mentions", environment, root, query, limit: MENTION_LIMIT };
}

export function chatSkillsCommand(environment: string, root: string | null): Command {
  return { area: "repo", environment, ask: { verb: "chat_skills", root } };
}
