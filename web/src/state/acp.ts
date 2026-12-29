import type { AcpAgentId } from "../protocol/AcpAgentId";
import type { AcpConfigOption } from "../protocol/AcpConfigOption";
import type { AcpModes } from "../protocol/AcpModes";
import type { AcpOffered } from "../protocol/AcpOffered";
import type { AgentPreset } from "../protocol/AgentPreset";
import type { Host } from "../protocol/Host";

export type AcpSeed = {
  modes: AcpModes | null;
  options: AcpConfigOption[];
};

export type AcpSeeds = Record<string, AcpSeed>;

const ACP_PREFIX = "Acp:";
const KEY_SEPARATOR = "/";

export function acpSeedKey(host: Host, agent: AcpAgentId): string {
  return `${JSON.stringify(host)}${KEY_SEPARATOR}${agent}`;
}

export function seedOf(offered: AcpOffered): AcpSeed {
  return { modes: offered.modes ?? null, options: offered.options };
}

export function withSeed(seeds: AcpSeeds, host: Host, agent: AcpAgentId, seed: AcpSeed): AcpSeeds {
  return { ...seeds, [acpSeedKey(host, agent)]: seed };
}

export function withoutSeed(seeds: AcpSeeds, host: Host, agent: AcpAgentId): AcpSeeds {
  const next = { ...seeds };
  delete next[acpSeedKey(host, agent)];
  return next;
}

export function acpAgent(harness: AgentPreset | undefined): AcpAgentId | undefined {
  if (!harness || !harness.startsWith(ACP_PREFIX)) return undefined;
  return harness.slice(ACP_PREFIX.length);
}

export function seedFor(seeds: AcpSeeds, host: Host | undefined, harness: AgentPreset | undefined): AcpSeed | undefined {
  const agent = acpAgent(harness);
  if (!host || !agent) return undefined;
  return seeds[acpSeedKey(host, agent)];
}
