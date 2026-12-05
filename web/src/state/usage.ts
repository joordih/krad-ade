import type { AgentPreset } from "../protocol/AgentPreset";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { Host } from "../protocol/Host";
import type { HostsSnapshot } from "../protocol/HostsSnapshot";
import type { Settings } from "../protocol/Settings";
import type { UsageShown } from "../protocol/UsageShown";
import type { UsageSnapshot } from "../protocol/UsageSnapshot";
import { detectedAgents } from "./harnesses";
import { PLAN_USAGE_HARNESSES, usageBlock, warnPercentOf, type Usage, type UsageBlock } from "./usageModel";

export * from "./usageModel";

export function usageFromSnapshot(snapshot: UsageSnapshot): UsageShown[] {
  return snapshot.shown;
}

export function sameUsage(left: UsageShown, right: UsageShown): boolean {
  return left.harness === right.harness && JSON.stringify(left.host) === JSON.stringify(right.host);
}

export function applyUsage(usage: Usage, shown: UsageShown): UsageShown[] {
  return [...usage.filter((known) => !sameUsage(known, shown)), shown];
}

export function usageShownFor(usage: Usage, host: Host, harness: AgentPreset): UsageShown | undefined {
  return usage.find((known) => known.harness === harness && JSON.stringify(known.host) === JSON.stringify(host));
}

export function usageHarnesses(
  hosts: HostsSnapshot | undefined,
  environment: string,
  host: Host,
  usage: Usage,
): AgentPreset[] {
  const installed = detectedAgents(hosts, environment, host);
  return PLAN_USAGE_HARNESSES.filter(
    (harness) => installed.includes(harness) || usageShownFor(usage, host, harness)?.reading != null,
  );
}

export function usageBlocks(
  usage: Usage,
  harnesses: readonly AgentPreset[],
  host: Host,
  settings: Settings | undefined,
  now: number,
): UsageBlock[] {
  const warnAt = warnPercentOf(settings);
  return harnesses.map((harness) => {
    const shown = usageShownFor(usage, host, harness);
    return usageBlock({ harness, reading: shown?.reading, note: shown?.note }, warnAt, now);
  });
}

export function sameHost(left: Host | undefined, right: Host | undefined): boolean {
  if (!left || !right) return left === right;
  return JSON.stringify(left) === JSON.stringify(right);
}

export function activeHost(environments: readonly EnvironmentData[], name: string | undefined): Host {
  return environments.find((environment) => environment.name === name)?.host ?? { kind: "local" };
}
