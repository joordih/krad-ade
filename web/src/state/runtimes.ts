import type { CloudRunnerId } from "../protocol/CloudRunnerId";

export type RuntimeKey = string;

export const LOCAL: RuntimeKey = "local";

const RUNNER_PREFIX = "runner:";

export function runnerKey(runner: CloudRunnerId): RuntimeKey {
  return `${RUNNER_PREFIX}${runner}`;
}

export function runnerOf(key: RuntimeKey): CloudRunnerId | undefined {
  if (!key.startsWith(RUNNER_PREFIX)) return undefined;
  const raw = key.slice(RUNNER_PREFIX.length);
  if (raw === "") return undefined;
  const runner = Number(raw);
  return Number.isSafeInteger(runner) ? runner : undefined;
}
