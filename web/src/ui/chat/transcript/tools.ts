import type { AnswerPart } from "../../../protocol/AnswerPart";
import type { AskVerdict } from "../../../protocol/AskVerdict";
import type { ChatMessage } from "../../../protocol/ChatMessage";
import type { ToolCall } from "../../../protocol/ToolCall";
import type { ToolKind } from "../../../protocol/ToolKind";

export type Block = { kind: "part"; part: Exclude<AnswerPart, { tool: ToolCall }>; at: number } | { kind: "tools"; calls: ToolCall[]; at: number };

const VERB: Record<Exclude<ToolKind, "Other">, string> = {
  Read: "Read",
  Edit: "Edit",
  Search: "Search",
  Shell: "Run",
  Fetch: "Fetch",
  Subagent: "Agent",
  Checklist: "Tasks",
  Question: "Ask",
  Plan: "Plan",
};

const AGENT_TOOL_PREFIX = "mcp__krad_code__";
const AGENT_TOOL_LABEL: Partial<Record<string, string>> = {
  agent_spawn: "Start subagent",
  agent_wait: "Check subagent",
  agent_read: "Read subagent",
  agent_send: "Message subagent",
  agent_close: "Close subagent",
  agent_list: "List subagents",
};

const VERDICT: Record<Extract<AskVerdict, string>, string> = {
  Allowed: "Allowed",
  AllowedAlways: "Always allowed",
  Denied: "Denied",
  Answered: "Answered",
  PlanRejected: "Plan rejected",
  Cancelled: "Cancelled",
};
const PLAN_APPROVED = "Plan approved";
const WORKING = "Working…";
const SUMMARY_SEPARATOR = ", ";
const CUT_MARK = "…";

function agentToolLabel(name: string): string | undefined {
  return name.startsWith(AGENT_TOOL_PREFIX) ? AGENT_TOOL_LABEL[name.slice(AGENT_TOOL_PREFIX.length)] : undefined;
}

export function toolVerb(call: ToolCall): string {
  return agentToolLabel(call.name) ?? (call.kind === "Other" ? call.name : VERB[call.kind]);
}

export function toolTarget(call: ToolCall): string {
  return oneLine(call.summary) || (call.edits?.[0]?.path ?? "");
}

export function verdictLabel(verdict: AskVerdict): string {
  return typeof verdict === "string" ? VERDICT[verdict] : PLAN_APPROVED;
}

function files(count: number): string {
  return count === 1 ? "1 file" : `${count} files`;
}

export function groupSummary(calls: readonly ToolCall[]): string {
  const [first] = calls;
  if (first && calls.length === 1) return agentToolLabel(first.name) ?? first.name;
  const explored = calls.filter((call) => call.kind === "Read" || call.kind === "Search").length;
  const edited = calls.filter((call) => call.kind === "Edit").length;
  const other = calls.length - explored - edited;
  if (explored === 0 && edited === 0) return `Ran ${calls.length} tools`;
  const parts: string[] = [];
  if (explored > 0) parts.push(`Explored ${files(explored)}`);
  if (edited > 0) parts.push(explored > 0 ? `edited ${edited}` : `Edited ${files(edited)}`);
  if (other > 0) parts.push(`ran ${other} ${other === 1 ? "tool" : "tools"}`);
  return parts.join(SUMMARY_SEPARATOR);
}

export function activityLabel(messages: readonly ChatMessage[]): string {
  const last = messages.at(-1);
  if (last?.speaker !== "assistant") return WORKING;
  const part = last.parts.filter((known) => !("thinking" in known)).at(-1);
  if (!part || !("tool" in part)) return WORKING;
  const summary = oneLine(part.tool.summary);
  return summary ? `${toolVerb(part.tool)} ${summary}` : `${toolVerb(part.tool)}${CUT_MARK}`;
}

export function oneLine(summary: string): string {
  const [first = "", ...rest] = summary.trim().split("\n");
  return rest.length > 0 ? `${first.trimEnd()}${CUT_MARK}` : first;
}

export function blocksOf(parts: readonly AnswerPart[]): Block[] {
  const usesTools = parts.some((part) => "tool" in part);
  const blocks: Block[] = [];
  parts.forEach((part, at) => {
    if (!("tool" in part)) {
      if ("ask" in part && part.ask.verdict === "Allowed" && usesTools) return;
      blocks.push({ kind: "part", part, at });
      return;
    }
    const last = blocks.at(-1);
    if (last?.kind === "tools") last.calls.push(part.tool);
    else blocks.push({ kind: "tools", calls: [part.tool], at });
  });
  return blocks;
}
