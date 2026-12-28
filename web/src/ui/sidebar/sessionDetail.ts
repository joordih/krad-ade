import type { AgentPreset } from "../../protocol/AgentPreset";
import type { AgentState } from "../../protocol/AgentState";
import type { AttentionKind } from "../../protocol/AttentionKind";
import type { TerminalNode } from "../../protocol/TerminalNode";
import { harnessLabel, type HarnessSource } from "../../state/harnesses";
import type { IconTone } from "../primitives/Icon";

export { sessionIcon } from "./sessionLook";

export type StatusLook = { icon: string; tone: IconTone; spins: boolean };

const STATUS_LOOK: Record<AgentState, StatusLook | undefined> = {
  Idle: undefined,
  Working: { icon: "loading-03", tone: "muted", spins: true },
  WaitingForInput: { icon: "radio-button", tone: "attention", spins: false },
  Done: { icon: "checkmark-circle-02", tone: "strong", spins: false },
};

const CAPTION_SEPARATOR = " · ";
const TABS_SUFFIX = "tabs";
const SHELL: AgentPreset = "Shell";

export type NoticeDot = { tone: "waiting" | "failed" | "unread"; label: string };

const NOTICE_DOT: Record<AttentionKind, NoticeDot> = {
  permission: { tone: "waiting", label: "Waiting for input" },
  ask: { tone: "waiting", label: "Waiting for input" },
  error: { tone: "failed", label: "Failed" },
  finished: { tone: "unread", label: "Finished" },
};

const STATE_NOTICE: Record<AgentState, AttentionKind | undefined> = {
  Idle: undefined,
  Working: undefined,
  WaitingForInput: "ask",
  Done: "finished",
};

const WORKING_LABEL = "Working";

export function sessionNotice(state: AgentState, raised: AttentionKind | undefined): AttentionKind | undefined {
  return raised ?? STATE_NOTICE[state];
}

export function noticeDot(kind: AttentionKind | undefined): NoticeDot | undefined {
  return kind && NOTICE_DOT[kind];
}

export function sessionTooltip(name: string, caption: string, state: AgentState, dot: NoticeDot | undefined): string {
  const status = dot?.label ?? (state === "Working" ? WORKING_LABEL : undefined);
  return [name, caption, status].filter((part) => part !== undefined).join(CAPTION_SEPARATOR);
}

export function statusLook(state: AgentState): StatusLook | undefined {
  return STATUS_LOOK[state];
}

export function sessionHarness(nodes: readonly TerminalNode[]): AgentPreset | undefined {
  return nodes.map((node) => node.harness).find((harness): harness is AgentPreset => harness != null && harness !== SHELL);
}

export function sessionCaption(nodes: readonly TerminalNode[], settings: HarnessSource | undefined): string {
  const harness = sessionHarness(nodes);
  const tabs = `${nodes.length} ${TABS_SUFFIX}`;
  return harness ? [harnessLabel(settings, harness), tabs].join(CAPTION_SEPARATOR) : tabs;
}
