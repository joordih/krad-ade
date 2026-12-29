import type { AcpPermissionOption } from "../../../protocol/AcpPermissionOption";
import type { AskKind } from "../../../protocol/AskKind";
import type { ToolKind } from "../../../protocol/ToolKind";

export const NOTE_HINT = "Enter sends";
export const DENIED_TEXT = "The user declined this";
export const OTHER_LABEL = "Other";
export const OTHER_PLACEHOLDER = "Your own answer";
export const CUSTOM_ANSWER_PLACEHOLDER = "Enter your custom answer here";
export const REASON_PLACEHOLDER = "Tell the agent what to do instead";
export const FEEDBACK_PLACEHOLDER = "What should the plan change?";
export const CANCEL_LABEL = "Cancel";

const QUESTIONS_TITLE = "Needs your input";
const PLAN_TITLE = "Ready to review the plan";

const ACP_ORDER: AcpPermissionOption["kind"][] = ["allow_once", "allow_always", "reject_once", "reject_always"];

export function toolTitle(tool: string, kind: ToolKind, summary: string, editPath?: string): string {
  const target = editPath || summary;
  switch (kind) {
    case "Shell":
      return `${tool} wants to run a command`;
    case "Edit":
      return `${tool} wants to edit ${target || "a file"}`;
    case "Read":
      return `${tool} wants to read ${target || "a file"}`;
    case "Search":
      return `${tool} wants to search`;
    case "Fetch":
      return `${tool} wants to fetch a URL`;
    case "Subagent":
      return `${tool} wants to launch a subagent`;
    default:
      return `${tool} wants permission`;
  }
}

export function askTitle(kind: AskKind): string {
  if ("permission" in kind) {
    const { tool, kind: toolKind, summary, edit } = kind.permission;
    return toolTitle(tool, toolKind, summary, edit?.path);
  }
  if ("questions" in kind) return QUESTIONS_TITLE;
  if ("plan" in kind) return PLAN_TITLE;
  if ("url" in kind) return `${kind.url.agent} wants to open a link`;
  const { tool } = kind.acp_permission;
  return toolTitle(tool.name, tool.kind, tool.summary, tool.edits?.[0]?.path);
}

export function rejects(option: AcpPermissionOption): boolean {
  return option.kind === "reject_once" || option.kind === "reject_always";
}

export function acpOptions(options: readonly AcpPermissionOption[], canAllowAlways: boolean): AcpPermissionOption[] {
  const seen = new Set<string>();
  const offered = options.filter((option) => {
    if (seen.has(option.id) || (option.kind === "allow_always" && !canAllowAlways)) return false;
    seen.add(option.id);
    return true;
  });
  return offered
    .map((option) => (option.name.trim() ? option : { ...option, name: option.id }))
    .sort((left, right) => ACP_ORDER.indexOf(left.kind) - ACP_ORDER.indexOf(right.kind));
}

export function isOtherLabel(label: string): boolean {
  return label.trim().replace(/[.…]+$/, "").toLowerCase() === OTHER_LABEL.toLowerCase();
}

export function linkHost(url: string): string | undefined {
  return URL.canParse(url) ? new URL(url).hostname : undefined;
}
