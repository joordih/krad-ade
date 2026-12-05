import type { AgentPreset } from "../../protocol/AgentPreset";
import type { AgentState } from "../../protocol/AgentState";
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

export const NEEDS_YOU = "needs you";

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
