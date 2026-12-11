import type { AcpAgent } from "../protocol/AcpAgent";
import type { AgentPreset } from "../protocol/AgentPreset";
import type { GatewayState } from "../protocol/GatewayState";
import type { Host } from "../protocol/Host";
import type { HostsSnapshot } from "../protocol/HostsSnapshot";
import type { OfferedTwin } from "../protocol/OfferedTwin";

export type HarnessSource = {
  default_harness?: AgentPreset;
  offered_twin?: OfferedTwin;
  acp?: { agents?: readonly AcpAgent[] } | null;
};

export type HarnessTone = "brand" | "gemini" | "antigravity" | "strong" | "accent" | "subtle";

type NativeHarness = Exclude<AgentPreset, `Acp:${string}`>;

export type HarnessChoice = {
  preset: AgentPreset;
  label: string;
  icon: string;
};

type AcpMark = "gemini" | "antigravity" | "command-code";

type BuiltInAcp = {
  id: string;
  name: string;
  standsFor?: NativeHarness;
  adapts?: NativeHarness;
  historyWith?: NativeHarness;
  mark?: AcpMark;
};

export const DEFAULT_CHAT_HARNESS: AgentPreset = "ClaudeCode";

export const NATIVE_HARNESSES: readonly AgentPreset[] = [
  "Shell",
  "ClaudeCode",
  "Codex",
  "Opencode",
  "Antigravity",
  "CommandCode",
  "Gateway",
];

const CHAT_ORDER: readonly AgentPreset[] = ["ClaudeCode", "Opencode", "Codex", "Gateway"];
const ACP_PREFIX = "Acp:" as const;
const ACP_DISPLAY_SUFFIX = " (ACP)";
const CLAUDE_CODE_ACP: AgentPreset = "Acp:claude-code-acp";

const BUILT_IN_ACP: readonly BuiltInAcp[] = [
  { id: "claude-code-acp", name: "Claude Code", standsFor: "ClaudeCode", adapts: "ClaudeCode" },
  { id: "codex-acp", name: "Codex", adapts: "Codex" },
  { id: "opencode", name: "opencode", adapts: "Opencode" },
  { id: "gemini-cli", name: "Gemini CLI", mark: "gemini" },
  { id: "antigravity", name: "Antigravity", adapts: "Antigravity", historyWith: "Antigravity", mark: "antigravity" },
  { id: "command-code", name: "Command Code", adapts: "CommandCode", historyWith: "CommandCode", mark: "command-code" },
];

const NATIVE_LABEL: Record<NativeHarness, string> = {
  Shell: "Shell",
  ClaudeCode: "Claude Code",
  Codex: "Codex",
  Opencode: "opencode",
  Antigravity: "Antigravity",
  CommandCode: "Command Code",
  Gateway: "Gateway",
};

const NATIVE_ICON: Record<NativeHarness, string> = {
  Shell: "computer-terminal-01",
  ClaudeCode: "brand-claude",
  Codex: "brand-openai",
  Opencode: "brand-opencode",
  Antigravity: "brand-antigravity",
  CommandCode: "brand-command-code",
  Gateway: "flow-connection",
};

const NATIVE_TONE: Record<NativeHarness, HarnessTone> = {
  Shell: "subtle",
  ClaudeCode: "brand",
  Codex: "strong",
  Opencode: "strong",
  Antigravity: "antigravity",
  CommandCode: "strong",
  Gateway: "accent",
};

const MARK_ICON: Record<AcpMark, string> = {
  gemini: "brand-gemini",
  antigravity: "brand-antigravity",
  "command-code": "brand-command-code",
};

const MARK_TONE: Record<AcpMark, HarnessTone> = {
  gemini: "gemini",
  antigravity: "antigravity",
  "command-code": "strong",
};

const ACP_ICON = "plug-socket";
const ACP_TONE: HarnessTone = "strong";

function isNative(preset: AgentPreset): preset is NativeHarness {
  return !preset.startsWith(ACP_PREFIX);
}

export function isAcpHarness(preset: AgentPreset): boolean {
  return preset.startsWith(ACP_PREFIX);
}

function acpId(preset: AgentPreset): string | undefined {
  return preset.startsWith(ACP_PREFIX) ? preset.slice(ACP_PREFIX.length) : undefined;
}

function builtInAcp(preset: AgentPreset): BuiltInAcp | undefined {
  const id = acpId(preset);
  return id ? BUILT_IN_ACP.find((agent) => agent.id === id) : undefined;
}

export function isChatHarness(preset: AgentPreset): boolean {
  return preset !== "Shell" && preset !== "Antigravity" && preset !== "CommandCode";
}

export function readsSharedSkills(preset: AgentPreset | undefined): boolean {
  return preset === "ClaudeCode";
}

export function chatHarness(preset: AgentPreset): AgentPreset {
  if (isChatHarness(preset)) return preset;
  const keeper = BUILT_IN_ACP.find((agent) => agent.historyWith === preset);
  return keeper ? `${ACP_PREFIX}${keeper.id}` : preset;
}

export function nativeTwin(preset: AgentPreset): AgentPreset {
  return builtInAcp(preset)?.standsFor ?? preset;
}

export function adaptedHarness(preset: AgentPreset): AgentPreset {
  return builtInAcp(preset)?.adapts ?? preset;
}

function offeredInstead(preset: AgentPreset, twin: OfferedTwin): AgentPreset | undefined {
  if (twin === "Acp" && isNative(preset)) {
    const standIn = BUILT_IN_ACP.find((agent) => agent.standsFor === preset);
    return standIn ? `${ACP_PREFIX}${standIn.id}` : undefined;
  }
  if (twin === "Native") return builtInAcp(preset)?.standsFor;
  return undefined;
}

export function isOffered(preset: AgentPreset, available: readonly AgentPreset[], twin: OfferedTwin = "Native"): boolean {
  const instead = offeredInstead(preset, twin);
  return !(instead && available.includes(instead));
}

export function harnessIcon(preset: AgentPreset): string {
  const shown = nativeTwin(preset);
  if (isNative(shown)) return NATIVE_ICON[shown];
  const mark = builtInAcp(shown)?.mark;
  return mark ? MARK_ICON[mark] : ACP_ICON;
}

export function harnessTone(preset: AgentPreset): HarnessTone {
  const shown = nativeTwin(preset);
  if (isNative(shown)) return NATIVE_TONE[shown];
  const mark = builtInAcp(shown)?.mark;
  return mark ? MARK_TONE[mark] : ACP_TONE;
}

export function harnessLabel(settings: HarnessSource | undefined, preset: AgentPreset): string {
  const id = acpId(preset);
  if (!id) return isNative(preset) ? NATIVE_LABEL[preset] : preset;
  const builtIn = builtInAcp(preset);
  if (builtIn) return builtIn.standsFor ? builtIn.name : `${builtIn.name}${ACP_DISPLAY_SUFFIX}`;
  const custom = settings?.acp?.agents?.find((agent) => agent.id === id);
  return custom ? `${custom.name}${ACP_DISPLAY_SUFFIX}` : id;
}

function customAcpPresets(settings: HarnessSource | undefined): AgentPreset[] {
  const builtInIds = new Set(BUILT_IN_ACP.map((agent) => agent.id));
  return (settings?.acp?.agents ?? [])
    .filter((agent) => !builtInIds.has(agent.id))
    .map((agent): AgentPreset => `${ACP_PREFIX}${agent.id}`);
}

export function harnessChoices(settings: HarnessSource | undefined): HarnessChoice[] {
  return [...NATIVE_HARNESSES, ...customAcpPresets(settings)].map((preset) => ({
    preset,
    label: harnessLabel(settings, preset),
    icon: harnessIcon(preset),
  }));
}

export function chatHarnesses(settings: HarnessSource | undefined): AgentPreset[] {
  const otherBuiltIns = BUILT_IN_ACP.map((agent): AgentPreset => `${ACP_PREFIX}${agent.id}`).filter(
    (preset) => preset !== CLAUDE_CODE_ACP,
  );
  return [CLAUDE_CODE_ACP, ...CHAT_ORDER, ...otherBuiltIns, ...customAcpPresets(settings)];
}

export function detectedAgents(hosts: HostsSnapshot | undefined, environment: string, host: Host | undefined): readonly AgentPreset[] {
  if (!hosts) return [];
  if (host && host.kind !== "local") return hosts.hosts.find((known) => known.environment === environment)?.agents ?? [];
  return hosts.local.find((known) => known.place.place === "native")?.agents ?? [];
}

export type SwitchPlace = {
  current: AgentPreset;
  detected: readonly AgentPreset[];
  gateway: GatewayState | undefined;
  inCloud: boolean;
};

export function switchableHarnesses(settings: HarnessSource | undefined, place: SwitchPlace): AgentPreset[] {
  const twin = settings?.offered_twin ?? "Native";
  const currentTwin = nativeTwin(place.current);
  return chatHarnesses(settings).filter((other) => {
    if (nativeTwin(other) === currentTwin) return false;
    if (!isOffered(other, place.detected, twin)) return false;
    if (other === "Gateway") return place.gateway?.state === "ready" && !place.inCloud;
    return place.detected.includes(other);
  });
}

export function defaultChatHarness(settings: HarnessSource | undefined): AgentPreset {
  const chosen = settings?.default_harness;
  if (!chosen) return DEFAULT_CHAT_HARNESS;
  const resolved = chatHarness(chosen);
  return isChatHarness(resolved) ? resolved : DEFAULT_CHAT_HARNESS;
}
