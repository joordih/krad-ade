import type { AcpPermissionOption } from "../../../protocol/AcpPermissionOption";
import type { ToolKind } from "../../../protocol/ToolKind";

export const NOTE_HINT = "Enter sends";
export const DENIED_TEXT = "The user declined this";
export const OTHER_LABEL = "Other";
export const OTHER_PLACEHOLDER = "Your own answer";
export const CUSTOM_ANSWER_PLACEHOLDER = "Enter your custom answer here";
export const REASON_PLACEHOLDER = "Tell the agent what to do instead";
export const FEEDBACK_PLACEHOLDER = "What should the plan change?";
export const PLAN_QUESTION = "Approve this plan?";

const TOOL_QUESTIONS: Partial<Record<ToolKind, string>> = {
  Shell: "Allow this command?",
  Read: "Allow reading this file?",
  Edit: "Allow this edit?",
  Search: "Allow this search?",
  Subagent: "Allow this subagent?",
  Plan: "Allow this plan update?",
  Fetch: "Allow this request?",
  Checklist: "Allow this plan update?",
};

const ACP_ORDER: AcpPermissionOption["kind"][] = ["allow_once", "allow_always", "reject_once", "reject_always"];

export function toolQuestion(name: string, kind: ToolKind): string {
  return TOOL_QUESTIONS[kind] ?? `Allow ${name}?`;
}

export function sortAcpOptions(options: readonly AcpPermissionOption[]): AcpPermissionOption[] {
  return [...options].sort((left, right) => ACP_ORDER.indexOf(left.kind) - ACP_ORDER.indexOf(right.kind));
}

export function isOtherLabel(label: string): boolean {
  return label.trim().replace(/[.…]+$/, "").toLowerCase() === OTHER_LABEL.toLowerCase();
}

export function linkHost(url: string): string | undefined {
  return URL.canParse(url) ? new URL(url).hostname : undefined;
}
